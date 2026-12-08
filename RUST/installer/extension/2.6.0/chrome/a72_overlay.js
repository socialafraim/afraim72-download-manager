/*!
 * AFRAIM72 Connector 2.6 — a72_overlay.js (NEW in 2.6, item 42)
 *
 * A light-weight VIDEO BADGE overlay. It does NOT replace the 2.5 floating pill
 * (content.js) — it re-uses its detection list when that script is present
 * (window.__a72VideoElements hook) and falls back to its own scan otherwise.
 *
 * Honest behavior contract (order §3 step 4 / matrix row 65):
 *  - The badge is drawn ONLY inside a CLOSED shadow root (attachShadow({mode:"closed"}))
 *    so page CSS/JS can neither restyle nor forge its internals.
 *  - The click listener refuses ANY synthetic event: `if (event.isTrusted !== true)`
 *    returns early — page scripts cannot press the badge (same law as the 2.5 pill).
 *  - A REAL click sends {type:"a72-overlay-add", url, pageUrl} → the background
 *    handles it through the SAME rpc "add" capture path the floating pill uses.
 *  - No badge is drawn without the per-site opt-in (the 2.5 least-privilege model):
 *    the overlay asks the background's getSiteOpts for this origin; nothing is
 *    drawn until the user opted the site in. The manifest registration is
 *    <all_urls> per the round brief, but the runtime gate keeps drawing opt-in
 *    only — stated here, in the package README, and in the exec report.
 *  - A badge is drawn only for videos with an actionable http(s) source —
 *    blob:/data: sources are page-local and the engine cannot fetch them, so
 *    drawing a "download" badge over them would be a fake promise.
 */

"use strict";

(() => {
  if (window.__a72Overlay26) return; // double-inject guard
  window.__a72Overlay26 = true;

  const api = (typeof browser !== "undefined" && browser && browser.runtime) ? browser : chrome;
  const LAYER_Z = 2147483645; // one step BELOW the 2.5 pill layer (2147483646)
  const EDGE_GAP = 6;
  const MIN_W = 80;           // badge only on meaningfully visible videos
  const MIN_H = 60;
  const OPTIN_TTL_MS = 10000; // honest re-check cadence (grant shows up ≤10s later)

  /* ------------------------------------------------------------- opt-in gate */

  let optInCache = { ok: false, at: 0 };

  function originPatternOf() {
    try {
      const u = new URL(location.href);
      if (!/^https?:$/.test(u.protocol)) return null;
      return u.origin + "/*";
    } catch (_) { return null; }
  }

  async function siteOptedIn(force) {
    const now = Date.now();
    if (!force && optInCache.at && now - optInCache.at < OPTIN_TTL_MS) return optInCache.ok;
    const pattern = originPatternOf();
    if (!pattern) { optInCache = { ok: false, at: now }; return false; }
    const opts = await new Promise((resolve) => {
      try {
        const p = api.runtime.sendMessage({ type: "getSiteOpts" });
        if (p && typeof p.then === "function") p.then(resolve, () => resolve(null));
        else api.runtime.sendMessage({ type: "getSiteOpts" }, (r) => resolve(api.runtime.lastError ? null : r));
      } catch (_) { resolve(null); }
    });
    const ok = !!(Array.isArray(opts) && opts.some((x) => x && x.pattern === pattern));
    optInCache = { ok, at: now };
    return ok;
  }

  /* ---------------------------------------------------------- video detection */

  function* walkDeep(startEl) {
    const stack = [startEl];
    while (stack.length) {
      const el = stack.pop();
      yield el;
      const kids = el.children;
      if (kids && kids.length) for (let i = kids.length - 1; i >= 0; i--) stack.push(kids[i]);
      if (el.shadowRoot) stack.push(el.shadowRoot); // OPEN shadow roots only (honest limit)
    }
  }

  function ownScan() {
    const found = new Set();
    for (const el of walkDeep(document.documentElement || document)) {
      if (el.tagName === "VIDEO") found.add(el);
      else if (el.tagName === "IFRAME") {
        try {
          const doc = el.contentDocument; // same-origin only (cross-origin throws)
          if (doc && doc.body) for (const v of doc.querySelectorAll("video")) found.add(v);
        } catch (_) { /* cross-origin — honest skip */ }
      }
    }
    return [...found];
  }

  function detectVideos() {
    // 2.6 hook: content.js exposes the exact elements it tracks; when it did not
    // run (e.g. MV2 session registration timing) this overlay scans itself.
    try {
      if (typeof window.__a72VideoElements === "function") {
        const els = window.__a72VideoElements();
        if (Array.isArray(els) && els.length) return els.filter((el) => el && el.tagName === "VIDEO");
      }
    } catch (_) { /* fall through to own scan */ }
    return ownScan();
  }

  function bestUrl(video) {
    const raw = (video && (video.currentSrc || video.src)) || "";
    if (raw) return raw;
    const src = video && video.querySelector ? video.querySelector("source[src]") : null;
    return (src && src.getAttribute("src")) || "";
  }

  function actionableUrl(url) {
    return /^https?:\/\//i.test(url || "");
  }

  /* ------------------------------------------------------------- badge layer */

  let host = null;
  let root = null; // CLOSED shadow root — page JS cannot reach it at all
  const badges = new Map(); // video element → { el, state, timer }

  const BADGE_CSS = `
    :host { all: initial; }
    *, *::before, *::after { box-sizing: border-box; }
    .badge {
      position: fixed; left: 0; top: 0; margin: 0;
      pointer-events: auto; will-change: transform;
      display: inline-flex; align-items: center; gap: 5px;
      background: linear-gradient(135deg, #4E96EE, #1B70DB);
      color: #fff; border: 0; border-radius: 999px; padding: 6px 11px;
      font: 700 11px/1 "Segoe UI", system-ui, sans-serif; letter-spacing: .2px;
      box-shadow: 0 8px 22px rgba(27,112,219,.45);
      cursor: pointer; opacity: 0; outline: none;
      direction: rtl; /* RTL-safe */
    }
    .badge:hover, .badge:focus-visible { transform: scale(1.05); }
    .badge.ok  { background: linear-gradient(135deg, #21B46A, #189A54); }
    .badge.bad { background: linear-gradient(135deg, #D64545, #B02A2A); }
    .badge[hidden] { display: none; }
    @media (prefers-reduced-motion: reduce) {
      .badge { transition: none !important; }
    }
  `;

  function ensureLayer() {
    if (host && host.isConnected) return;
    host = document.createElement("div");
    host.id = "a72-overlay-host"; // styles come from a72_overlay.css (page-injected)
    host.style.cssText = "all:initial; display:block; position:fixed; inset:0; width:100%; height:100%;" +
      " margin:0; border:0; padding:0; z-index:" + LAYER_Z + "; pointer-events:none; background:transparent;";
    try { root = host.attachShadow({ mode: "closed" }); } // CLOSED — the whole point
    catch (_) { root = null; return; } // no shadow support → draw nothing (honest)
    const style = document.createElement("style");
    style.textContent = BADGE_CSS;
    root.appendChild(style);
    (document.documentElement || document).appendChild(host);
  }

  function makeBadge(video) {
    ensureLayer();
    if (!root) return null;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "badge";
    btn.setAttribute("aria-label", "تحميل هذا الفيديو بـ AFRAIM72");
    btn.textContent = "⬇ A72";
    // isTrusted GUARD: synthetic clicks (page scripts, fake events) never act.
    btn.addEventListener("click", (event) => {
      if (event.isTrusted !== true) return; // ignore forged/synthetic clicks
      event.preventDefault();
      event.stopPropagation();
      const url = bestUrl(video);
      if (!actionableUrl(url)) return;
      sendAdd(btn, url);
    });
    root.appendChild(btn);
    return btn;
  }

  async function sendAdd(btn, url) {
    setState(btn, "…");
    const res = await new Promise((resolve) => {
      try {
        const p = api.runtime.sendMessage({ type: "a72-overlay-add", url, pageUrl: location.href });
        if (p && typeof p.then === "function") p.then(resolve, (e) => resolve({ rpc: { ok: false, message: String(e && e.message || e) } }));
        else api.runtime.sendMessage({ type: "a72-overlay-add", url, pageUrl: location.href }, (r) => {
          const e = api.runtime.lastError;
          resolve(e ? { rpc: { ok: false, message: e.message } } : r);
        });
      } catch (e) { resolve({ rpc: { ok: false, message: String(e) } }); }
    });
    const r = res && res.rpc ? res.rpc : res;
    if (r && r.ok) {
      setState(btn, "✓ أُرسل", "ok", 2000);
    } else {
      // honest failure — the badge says so and keeps nothing fake on screen
      setState(btn, "✕ فشل", "bad", 2600);
    }
  }

  function setState(btn, text, kind, revertMs) {
    btn.textContent = text;
    btn.className = "badge" + (kind ? " " + kind : "");
    clearTimeout(btn.__a72Timer);
    if (revertMs) btn.__a72Timer = setTimeout(() => { btn.textContent = "⬇ A72"; btn.className = "badge"; }, revertMs);
  }

  /* ------------------------------------------------------------ placement */

  function placeAll() {
    if (!root) return;
    const vw = window.innerWidth, vh = window.innerHeight;
    for (const [video, rec] of badges) {
      if (!video.isConnected || !rec.el) { destroyBadge(video); continue; }
      const r = video.getBoundingClientRect();
      const visible = r.width >= MIN_W && r.height >= MIN_H && r.bottom > 0 && r.top < vh && r.right > 0 && r.left < vw;
      if (!visible) { rec.el.style.opacity = "0"; rec.el.style.pointerEvents = "none"; continue; }
      const bw = rec.el.offsetWidth || 64, bh = rec.el.offsetHeight || 26;
      let x = Math.min(Math.max(r.left + EDGE_GAP, EDGE_GAP), Math.max(EDGE_GAP, vw - bw - EDGE_GAP));
      let y = r.top - bh - EDGE_GAP;
      if (y < EDGE_GAP) y = Math.min(r.bottom + EDGE_GAP, Math.max(EDGE_GAP, vh - bh - EDGE_GAP));
      rec.el.style.opacity = "1";
      rec.el.style.pointerEvents = "auto";
      rec.el.style.transform = "translate3d(" + Math.round(x) + "px," + Math.round(y) + "px,0)";
    }
  }

  function destroyBadge(video) {
    const rec = badges.get(video);
    if (rec && rec.el && rec.el.parentNode) rec.el.parentNode.removeChild(rec.el);
    if (rec && rec.el) clearTimeout(rec.el.__a72Timer);
    badges.delete(video);
  }

  let rafId = 0;
  function markDirty() {
    if (rafId) return;
    rafId = requestAnimationFrame(() => { rafId = 0; placeAll(); });
  }

  let rescanTimer = 0;
  function scheduleRescan() {
    if (rescanTimer) return;
    rescanTimer = setTimeout(() => { rescanTimer = 0; scan(false); }, 200); // debounced
  }

  async function scan(forceOptInCheck) {
    const optedIn = await siteOptedIn(forceOptInCheck);
    if (!optedIn) {
      // 2.5 least-privilege model: without the per-site opt-in the overlay draws
      // NOTHING (no invented surface). The cache expires in ≤10s so a later
      // grant is picked up on the next scan.
      for (const video of [...badges.keys()]) destroyBadge(video);
      return;
    }
    for (const video of detectVideos()) {
      if (badges.has(video)) continue;
      if (!actionableUrl(bestUrl(video))) continue; // no fake promise over blob:/data:
      const el = makeBadge(video);
      if (el) badges.set(video, { el });
    }
    for (const video of [...badges.keys()]) if (!video.isConnected) destroyBadge(video);
    markDirty();
  }

  const mo = new MutationObserver((muts) => {
    for (const m of muts) {
      for (const n of m.addedNodes) {
        if (n.nodeType === 1 && (n.tagName === "VIDEO" || n.tagName === "IFRAME" || (n.querySelector && n.querySelector("video,iframe")))) { scheduleRescan(); return; }
      }
    }
  });

  /* -------------------------------------------------------------- lifecycle */

  window.addEventListener("scroll", markDirty, { capture: true, passive: true });
  window.addEventListener("resize", markDirty, { passive: true });
  document.addEventListener("fullscreenchange", () => { markDirty(); scheduleRescan(); });
  setInterval(() => { scan(true); }, OPTIN_TTL_MS); // opt-in re-check + layout safety net

  mo.observe(document.documentElement || document, { childList: true, subtree: true });

  scan(true);
})();
