/*!
 * AFRAIM72 Connector 2.5 — content script (page side)
 * Runs ONLY on sites the user opted in to (per-site opt-in, guide §0):
 *  - Chrome/Edge MV3: registered via chrome.scripting.registerContentScripts
 *    after chrome.permissions.request({origins:[origin+"/*"]}) (persistent).
 *  - Firefox MV2: injected via browser.tabs.executeScript / contentScripts.register
 *    after optional permission grant.
 *
 * Owner requirements implemented here (verbatim from the owner, T6-A17):
 *   #4 «والاكستنشن العئمه تحس بجميع الفيديوهات وتظهر فوقيها» → collectVideos()
 *       finds ALL videos: HTMLVideoElement anywhere in the document, videos inside
 *       OPEN shadow roots, same-origin iframe documents (where access is permitted),
 *       and every video's real source (direct .mp4/.webm/..., blob: page-local
 *       streams, .m3u8 HLS playlists). Dedupe is by element identity (Map keyed on
 *       the element itself). For EVERY visible video a pill is anchored ABOVE the
 *       video's top edge (position:fixed from getBoundingClientRect, 8px gap — it
 *       can never cover the player's bottom controls), recalculated on
 *       scroll/resize/fullscreen through a rAF-throttled batched
 *       read-then-write loop, living on a dedicated top layer
 *       (z-index 2147483646, pointer-events pass through the empty layer).
 *   #1 «الاكستنشن عاوزه يكون سلس في الحركه» → every motion here is transform /
 *       opacity only (composited, GPU-friendly), 160-200ms ease-out
 *       (cubic-bezier(.22,.75,.25,1)); positions are applied as translate3d with
 *       NO transition (no scroll lag), entrances/exits/hovers use transitions;
 *       zero width/height/top/left animations; prefers-reduced-motion turns all
 *       of it off.
 *
 * All UI (pill / panel / toast) lives in one fixed host element with a shadow
 * root — page CSS cannot bleed in and our CSS cannot bleed out.
 */

"use strict";

(() => {
  if (window.__a72Connector25) return; // double-inject guard
  window.__a72Connector25 = true;

  const api = (typeof browser !== "undefined" && browser && browser.runtime) ? browser : chrome;
  const LAYER_Z = 2147483646;
  const EDGE_GAP = 8;      // pill always sits ≥8px above the video's top edge
  const MIN_W = 40;        // below this the video is invisible/unanchored (still
  const MIN_H = 40;        // reported to the popup — detection stays "ALL videos")
  const EASE = "cubic-bezier(.22,.75,.25,1)"; // design token --ease (guide §9)

  /* ------------------------------------------------------------ layer */

  let host = null;
  let root = null;
  let panel = null;
  let toastEl = null;
  let toastTimer = 0;
  let openRec = null; // video record whose panel is open

  const SHADOW_CSS = `
    :host { all: initial; }
    *, *::before, *::after { box-sizing: border-box; }
    button { font: inherit; cursor: pointer; }

    /* ————— the floating pill (guide §4.1 anatomy, v2.5 smooth-motion port) ————— */
    .pill {
      position: fixed; left: 0; top: 0; margin: 0;
      pointer-events: auto; will-change: transform; /* transform carries position — no top/left writes */
      opacity: 0;                                    /* unplaced pills stay invisible */
    }
    .pill-in {
      display: flex; align-items: center; gap: 8px;
      background: linear-gradient(135deg, #4E96EE, #1B70DB);
      border-radius: 999px; padding: 9px 14px;
      color: #fff; font: 700 11.5px/1 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;
      box-shadow: 0 10px 30px rgba(27,112,219,.45);
      white-space: nowrap; cursor: pointer; position: relative; overflow: hidden;
      /* entrance + hover are transform/opacity only — composited, GPU-friendly */
      animation: a72-pill-in 180ms ${EASE} both;
      transition: transform 160ms ${EASE}, opacity 160ms ${EASE};
      outline: none;
    }
    .pill:hover .pill-in, .pill:focus-visible .pill-in { transform: scale(1.04); }
    .pill:focus-visible .pill-in { box-shadow: 0 0 0 3px rgba(255,255,255,.85), 0 10px 30px rgba(27,112,219,.45); }
    .pill-in::before { /* pill-pulse 2.2s — scale + opacity only (guide §10 #15) */
      content: ""; position: absolute; inset: 0; border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,.55);
      animation: a72-pill-pulse 2.2s ${EASE} infinite; pointer-events: none;
    }
    .pill-in svg { width: 14px; height: 14px; flex: 0 0 auto; display: block; }
    .pill .pl { letter-spacing: .2px; }
    .pill .ql {
      font: 700 10px/1 "Cascadia Mono","Consolas",monospace;
      background: rgba(255,255,255,.18); border-radius: 999px; padding: 3px 7px;
      opacity: .95;
    }
    .pill.sent .pill-in { background: linear-gradient(135deg, #21B46A, #189A54); }
    .pill.sent .pill-in::before { animation: none; }

    /* ————— mini panel opened by the pill ————— */
    .panel {
      position: fixed; left: 0; top: 0; width: 300px;
      pointer-events: auto; will-change: transform;
      background: #fff; border: 1px solid #E5E9F2; border-radius: 14px;
      box-shadow: 0 18px 44px rgba(15,30,65,.22), 0 3px 10px rgba(15,30,65,.10);
      padding: 12px; color: #17233B;
      font: 400 12px/1.45 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;
      opacity: 0; transform: translateY(6px) scale(.97);
      transition: opacity 180ms ${EASE}, transform 180ms ${EASE}; /* enter/leave = fade+lift, no layout animation */
    }
    .panel.open { opacity: 1; transform: translateY(0) scale(1); }
    .panel[hidden] { display: none; }
    .ph { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; }
    .ph .ttl { flex: 1; min-width: 0; font-weight: 700; font-size: 12.5px;
               overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .ph .x { width: 24px; height: 24px; flex: 0 0 auto; border: 1px solid #D7DDEA; background: #fff;
             border-radius: 8px; display: grid; place-items: center; color: #97A1B8;
             transition: color 150ms ${EASE}, border-color 150ms ${EASE}, background-color 150ms ${EASE}; }
    .ph .x:hover { color: #17233B; border-color: #97A1B8; }
    .purl { display: flex; gap: 6px; align-items: stretch; margin-bottom: 8px; }
    .purl code {
      flex: 1; min-width: 0; font: 500 10.5px/1.4 "Cascadia Mono","Consolas",monospace;
      background: #F6F7FB; border: 1px solid #E5E9F2; border-radius: 8px; padding: 6px 8px;
      overflow: hidden; text-overflow: ellipsis; white-space: nowrap; direction: ltr; text-align: left;
    }
    .purl .cp { flex: 0 0 auto; border: 1px solid #D7DDEA; background: #fff; color: #5C6A84;
                border-radius: 8px; padding: 0 9px; font-size: 10.5px; font-weight: 700;
                transition: color 150ms ${EASE}, border-color 150ms ${EASE}, background-color 150ms ${EASE}; }
    .purl .cp:hover { color: #1B70DB; border-color: #1B70DB; background: #E9F1FE; }
    .purl .cp.ok { color: #189A54; border-color: #189A54; background: #E9F7EF; }
    .pqs { display: flex; flex-wrap: wrap; gap: 5px; margin-bottom: 10px; }
    .qchip {
      font: 700 9.5px/1 "Cascadia Mono","Consolas",monospace;
      background: #E9F1FE; color: #0B3E8F; border-radius: 5px; padding: 3px 6px;
    }
    .qchip.dim { background: #F6F7FB; color: #97A1B8; }
    .pacts { display: flex; gap: 7px; }
    .pacts .dl {
      flex: 1; border: 0; border-radius: 11px; padding: 9px 12px;
      background: linear-gradient(135deg, #4E96EE, #1B70DB); color: #fff;
      font-weight: 700; font-size: 12px; display: flex; align-items: center; justify-content: center; gap: 7px;
      transition: transform 160ms ${EASE}, opacity 160ms ${EASE};
    }
    .pacts .dl:hover:not(:disabled) { transform: translateY(-1px); }
    .pacts .dl:disabled { opacity: .55; cursor: not-allowed; }
    .pacts .dl svg { width: 13px; height: 13px; }
    .pmsg { margin-top: 8px; font-size: 11px; line-height: 1.5; border-radius: 9px; padding: 7px 9px;
            opacity: 1; transition: opacity 160ms ${EASE}; }
    .pmsg.good { background: #E9F7EF; color: #12663A; }
    .pmsg.bad  { background: #FBECEC; color: #8F2F2F; }
    .pmsg.info { background: #F6F7FB; color: #5C6A84; }

    /* ————— toast (guide §10 #10 — toast-in, transform/opacity only) ————— */
    .toast {
      position: fixed; left: 0; bottom: 18px; max-width: min(460px, calc(100vw - 24px));
      pointer-events: none; will-change: transform;
      background: #fff; border: 1px solid #E5E9F2; border-radius: 11px; padding: 8px 12px;
      box-shadow: 0 12px 30px rgba(4,12,30,.25);
      font: 600 11.5px/1.45 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; color: #17233B;
      opacity: 0; transform: translateY(10px);
      transition: opacity 200ms ${EASE}, transform 200ms ${EASE};
    }
    .toast.show { opacity: 1; transform: translateY(0); }
    .toast.good { border-color: #BFE6CF; color: #12663A; }
    .toast.bad  { border-color: #EFC9C9; color: #8F2F2F; }

    @keyframes a72-pill-in { from { opacity: 0; transform: translateY(-4px) scale(.96); }
                             to   { opacity: 1; transform: translateY(0) scale(1); } }
    @keyframes a72-pill-pulse { 0% { opacity: .8; transform: scale(1); }
                                70%, 100% { opacity: 0; transform: scale(1.18); } }

    /* Owner requirement #1: respect the OS reduced-motion setting — all motion off. */
    @media (prefers-reduced-motion: reduce) {
      *, *::before, *::after {
        animation-duration: .01ms !important; animation-iteration-count: 1 !important;
        transition-duration: .01ms !important;
      }
    }
  `;

  const ARROW_SVG = '<svg viewBox="0 0 48 48" aria-hidden="true"><path fill="#B7E0FC" d="M21.8 20h4.4v10.2h6.6L24 41 15.2 30.2h6.6z"/><path fill="#fff" d="M21.8 7h4.4v13.2h-4.4z"/></svg>';

  function ensureLayer() {
    if (host && host.isConnected) return;
    host = document.createElement("div");
    host.id = "a72-layer-host";
    host.style.cssText = `all:initial; display:block; position:fixed; inset:0; width:100vw; height:100vh;` +
      ` margin:0; border:0; padding:0; z-index:${LAYER_Z}; pointer-events:none; background:transparent;`;
    try { root = host.attachShadow({ mode: "open" }); }
    catch (_) { root = host; /* ancient browsers: degrade, still functional */ }
    const style = document.createElement("style");
    style.textContent = SHADOW_CSS;
    root.appendChild(style);
    panel = document.createElement("div");
    panel.className = "panel";
    panel.setAttribute("hidden", "");
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-label", "AFRAIM72 — تفاصيل الفيديو");
    root.appendChild(panel);
    toastEl = document.createElement("div");
    toastEl.className = "toast";
    toastEl.setAttribute("hidden", "");
    root.appendChild(toastEl);
    // Our own children click / key handlers
    panel.addEventListener("click", onPanelClick);
    panel.addEventListener("keydown", onPanelKey);
    root.addEventListener("click", onRootClick);
    (document.documentElement || document).appendChild(host);
  }

  /* ---------------------------------------------------- video detection */

  const tracked = new Map();      // video element → record (dedupe by element identity)
  let seq = 0;

  /**
   * Depth walk across light DOM + OPEN shadow roots (guide: "shadow-roots scan").
   * Does NOT cross into closed shadow roots (browser-blocked — stated honestly
   * in the README) and does NOT leave the top document.
   */
  function* walkDeep(startEl) {
    const stack = [startEl];
    while (stack.length) {
      const el = stack.pop();
      yield el;
      const kids = el.children;
      if (kids && kids.length) for (let i = kids.length - 1; i >= 0; i--) stack.push(kids[i]);
      if (el.shadowRoot) stack.push(el.shadowRoot); // open shadow root only
    }
  }

  function sameOriginDoc(iframe) {
    try {
      const doc = iframe.contentDocument;
      if (doc && doc.body) return doc; // throws for cross-origin → permitted only
      return null;
    } catch (_) { return null; }
  }

  /** Every video element reachable: light DOM + open shadow roots + same-origin iframes. */
  function collectVideoElements() {
    const found = new Set(); // element identity dedupe
    for (const el of walkDeep(document.documentElement || document)) {
      if (el.tagName === "VIDEO") found.add(el);
      else if (el.tagName === "IFRAME") {
        const doc = sameOriginDoc(el);
        if (doc) for (const v of doc.querySelectorAll("video")) found.add(v);
      }
    }
    return [...found];
  }

  function classify(url) {
    if (!url) return { kind: "unknown", label: "رابط غير معروف" };
    const u = url.toLowerCase();
    if (u.startsWith("blob:")) return { kind: "blob", label: "blob: (بث محلي للصفحة)" };
    if (u.startsWith("data:")) return { kind: "data", label: "data:" };
    if (u.includes(".m3u8")) return { kind: "hls", label: "HLS .m3u8" };
    if (/\.(mp4|webm|mov|mkv|avi|m4v|ogv)(\?|#|$)/.test(u)) return { kind: "file", label: (u.match(/\.(\w{3,4})(\?|#|$)/) || [])[1] || "file" };
    return { kind: "stream", label: "بث/مباشر؟" };
  }

  function bestUrl(video) {
    const raw = video.currentSrc || video.src || "";
    if (raw) return raw;
    const src = video.querySelector && video.querySelector("source[src]");
    if (src && src.getAttribute("src")) return src.getAttribute("src");
    return "";
  }

  function collectQualities(video) {
    const out = [];
    const w = video.videoWidth || 0, h = video.videoHeight || 0;
    if (w && h) {
      const tier = h >= 2000 ? "4K+" : h >= 1400 ? "1440p" : h >= 1000 ? "1080p" : h >= 700 ? "720p" : h >= 400 ? "480p" : h >= 200 ? "240p" : "low";
      out.push(w + "×" + h + " (" + tier + ")");
    }
    for (const s of (video.querySelectorAll ? video.querySelectorAll("source") : [])) {
      const su = s.getAttribute("src") || "";
      if (!su) continue;
      const c = classify(su);
      out.push(c.label + (su.length < 48 ? " · " + su : ""));
      if (out.length >= 6) break;
    }
    const main = classify(bestUrl(video));
    if (main.kind !== "unknown") out.push(main.label);
    return [...new Set(out)].slice(0, 6);
  }

  function fileNameOf(url) {
    if (!url) return "";
    try {
      if (url.startsWith("blob:") || url.startsWith("data:")) return "";
      const u = new URL(url, location.href);
      const seg = u.pathname.split("/").filter(Boolean).pop() || "";
      return decodeURIComponent(seg);
    } catch (_) { return ""; }
  }

  function makeRecord(video) {
    const url = bestUrl(video);
    const c = classify(url);
    return {
      el: video,
      id: "v" + (++seq),
      url,
      kind: c.kind,
      kindLabel: c.label,
      qualities: collectQualities(video),
      fileName: fileNameOf(url),
      pill: null,
      sent: false,
    };
  }

  function refreshRecord(rec) {
    rec.url = bestUrl(rec.el);
    const c = classify(rec.url);
    rec.kind = c.kind; rec.kindLabel = c.label;
    rec.qualities = collectQualities(rec.el);
    rec.fileName = fileNameOf(rec.url);
    if (rec.pill) {
      const ql = rec.pill.querySelector(".ql");
      if (ql) { ql.textContent = qualityChip(rec); ql.hidden = !qualityChip(rec); }
    }
    if (openRec === rec && !panel.hidden) fillPanel(rec);
  }

  function qualityChip(rec) {
    const q = rec.qualities && rec.qualities[0];
    if (!q) return "";
    const m = q.match(/\((\w+)\)/);
    return m ? m[1] : q.slice(0, 12);
  }

  function isVideoVisible(video) {
    const r = video.getBoundingClientRect();
    return r.width >= MIN_W && r.height >= MIN_H;
  }

  /* ------------------------------------------------------------- pills */

  function buildPill(rec) {
    ensureLayer();
    const pill = document.createElement("div");
    pill.className = "pill";
    pill.dataset.id = rec.id;
    pill.setAttribute("role", "button");
    pill.setAttribute("tabindex", "0");
    pill.setAttribute("aria-label", "تحميل هذا الفيديو بـ AFRAIM72 — قائمة التنزيلات");
    const chip = qualityChip(rec);
    pill.innerHTML =
      '<div class="pill-in">' + ARROW_SVG +
      '<span class="pl">AFRAIM72</span>' +
      (chip ? '<span class="ql">' + escapeHtml(chip) + "</span>" : '<span class="ql" hidden></span>') +
      "</div>";
    pill.addEventListener("click", onPillClick);
    pill.addEventListener("keydown", onPillKey);
    root.appendChild(pill);
    rec.pill = pill;
  }

  function destroyPill(rec) {
    if (rec.pill && rec.pill.parentNode) rec.pill.parentNode.removeChild(rec.pill);
    rec.pill = null;
    if (openRec === rec) closePanel();
  }

  /** Batched read→write placement. Positions via translate3d only — never top/left. */
  function placeAll() {
    ensureLayer();
    const jobs = [];
    for (const rec of tracked.values()) {
      if (!rec.pill) continue;
      if (!rec.el.isConnected) continue;
      const r = rec.el.getBoundingClientRect();
      const pw = rec.pill.offsetWidth || 0;
      const ph = rec.pill.offsetHeight || 0;
      jobs.push({ rec, r, pw, ph });
    }
    let panelJob = null;
    if (openRec && panel && !panel.hidden) {
      const pp = (openRec.pill && openRec.pill.getBoundingClientRect()) || null;
      panelJob = { pp, pw: panel.offsetWidth, ph: panel.offsetHeight };
    }
    // writes after all reads (single layout pass → no thrash)
    for (const j of jobs) {
      const { rec, r, pw, ph } = j;
      const visible = r.width >= MIN_W && r.height >= MIN_H;
      rec.pill.style.opacity = visible ? "1" : "0";
      rec.pill.style.pointerEvents = visible ? "auto" : "none";
      if (!visible) continue;
      let x = Math.min(Math.max(r.left, EDGE_GAP), Math.max(EDGE_GAP, window.innerWidth - pw - EDGE_GAP));
      // ABOVE the video's top edge with an 8px gap → player bottom controls untouched.
      let y = r.top - ph - EDGE_GAP;
      if (y < EDGE_GAP) y = r.top + EDGE_GAP; // no room above → just inside the top edge (controls live at the bottom)
      rec.pill.style.transform = "translate3d(" + Math.round(x) + "px," + Math.round(y) + "px,0)";
      j.x = x; j.y = y;
    }
    if (panelJob && panelJob.pp) {
      const pillJob = jobs.find((x) => x.rec === openRec);
      const px = pillJob ? pillJob.x : Math.max(EDGE_GAP, (window.innerWidth - panelJob.pw) / 2);
      const py = pillJob ? (pillJob.y + (pillJob.ph || 34) + EDGE_GAP) : EDGE_GAP * 2;
      const x = Math.min(Math.max(EDGE_GAP, px), Math.max(EDGE_GAP, window.innerWidth - panelJob.pw - EDGE_GAP));
      const y = Math.min(Math.max(EDGE_GAP, py), Math.max(EDGE_GAP, window.innerHeight - panelJob.ph - EDGE_GAP));
      panel.style.transform = "translate3d(" + Math.round(x) + "px," + Math.round(y) + "px,0)";
    }
  }

  /* -------- rAF-throttled repositioning (owner requirement #1: smooth) -------- */

  let dirty = false;
  let idleFrames = 0;
  let rafId = 0;

  function markDirty() {
    dirty = true;
    idleFrames = 0;
    if (!rafId) rafId = requestAnimationFrame(step);
  }

  function step() {
    rafId = 0;
    if (dirty) {
      dirty = false;
      idleFrames = 0;
      pruneDisconnected();
      placeAll();
    } else {
      idleFrames++;
    }
    if (idleFrames < 2) rafId = requestAnimationFrame(step); // settles after 2 clean frames
  }

  function pruneDisconnected() {
    for (const [video, rec] of tracked) {
      if (!video.isConnected) { destroyPill(rec); tracked.delete(video); }
    }
  }

  function schedulePlaceAllSoon() { setTimeout(markDirty, 16); }

  /* ------------------------------------------------------------ scan */

  let rescanTimer = 0;

  function scan() {
    ensureLayer();
    const found = collectVideoElements();
    for (const video of found) {
      if (tracked.has(video)) { refreshRecord(tracked.get(video)); continue; }
      const rec = makeRecord(video);
      tracked.set(video, rec);   // every video is tracked (popup gets the full list)…
      attachVideoListeners(video, rec);
      if (isVideoVisible(video)) { buildPill(rec); rec.pill.style.opacity = "0"; } // …visible ones get a pill
    }
    pruneDisconnected();
    markDirty();
  }

  function scheduleRescan() {
    if (rescanTimer) return;
    rescanTimer = setTimeout(() => { rescanTimer = 0; scan(); }, 150); // debounced SPA mutations
  }

  function attachVideoListeners(video, rec) {
    const onMeta = () => refreshRecord(rec);
    video.addEventListener("loadedmetadata", onMeta, { passive: true });
    video.addEventListener("emptied", onMeta, { passive: true });
    rec.detach = () => { video.removeEventListener("loadedmetadata", onMeta); video.removeEventListener("emptied", onMeta); };
  }

  const mo = new MutationObserver((muts) => {
    for (const m of muts) {
      for (const n of m.addedNodes) {
        if (n.nodeType !== 1) continue;
        if (n.tagName === "VIDEO" || n.tagName === "IFRAME" || (n.querySelector && n.querySelector("video,iframe"))) { scheduleRescan(); return; }
      }
      for (const n of m.removedNodes) {
        if (n.nodeType !== 1) continue;
        if (n.tagName === "VIDEO" || n.tagName === "IFRAME" || (n.querySelector && n.querySelector("video,iframe"))) { scheduleRescan(); return; }
      }
    }
  });

  /* -------------------------------------------------------- pill events */

  function recOfTarget(t) {
    const pill = t && t.closest ? t.closest(".pill") : null;
    if (!pill) return null;
    for (const rec of tracked.values()) if (rec.pill === pill) return rec;
    return null;
  }

  function onPillClick(e) {
    if (!e.isTrusted) return; // guide §13-5: only the user can press it — pages cannot
    const rec = recOfTarget(e.target);
    if (!rec) return;
    e.preventDefault();
    e.stopPropagation();
    openPanel(rec);
  }

  function onPillKey(e) {
    if (!e.isTrusted) return;
    if (e.key !== "Enter" && e.key !== " ") return;
    const rec = recOfTarget(e.target);
    if (!rec) return;
    e.preventDefault();
    openPanel(rec);
  }

  function onRootClick(e) {
    // clicks anywhere in our layer outside the panel close it
    const t = e.target;
    if (panel && !panel.contains(t) && t !== panel) closePanel();
  }

  /* ------------------------------------------------------------ panel */

  function openPanel(rec) {
    ensureLayer();
    openRec = rec;
    fillPanel(rec);
    panel.hidden = false;
    panel.classList.remove("open");
    // next frame → CSS transition (opacity+transform 180ms) plays
    requestAnimationFrame(() => requestAnimationFrame(() => panel.classList.add("open")));
    markDirty();
    schedulePlaceAllSoon();
  }

  function closePanel() {
    if (!panel || panel.hidden) return;
    panel.classList.remove("open");
    openRec = null;
    setTimeout(() => { if (!openRec) panel.hidden = true; }, 200); // matches transition
  }

  function fillPanel(rec) {
    const name = rec.fileName || rec.kindLabel || "فيديو في الصفحة";
    panel.innerHTML =
      '<div class="ph"><span class="ttl">' + escapeHtml(name) + '</span><button class="x" title="إغلاق">✕</button></div>' +
      '<div class="purl"><code>' + escapeHtml(rec.url || "لم يُكتشف رابط مباشر — استخدم فحص الصفحة في البرنامج") + '</code>' +
      (rec.url ? '<button class="cp" data-cp="1">نسخ</button>' : "") + "</div>" +
      '<div class="pqs">' + rec.qualities.map((q) => '<span class="qchip">' + escapeHtml(q) + "</span>").join("") +
      (rec.qualities.length ? "" : '<span class="qchip dim">لا جودات معلنة بعد — سيقوم البرنامج بالفحص</span>') +
      "</div>" +
      '<div class="pacts"><button class="dl"' + (rec.url && rec.kind !== "data" ? "" : " disabled") + ' data-dl="1">' + ARROW_SVG + "تحميل / Download</button></div>" +
      '<div class="pmsg info" hidden></div>';
    const dl = panel.querySelector(".dl");
    if (dl && rec.sent) dl.disabled = true;
  }

  function setPanelMsg(text, kind) {
    const m = panel.querySelector(".pmsg");
    if (!m) return;
    m.hidden = false;
    m.className = "pmsg " + (kind || "info");
    m.textContent = text;
  }

  function onPanelClick(e) {
    if (!e.isTrusted) return;
    const t = e.target.closest ? e.target.closest("button") : null;
    if (!t) return;
    if (t.classList.contains("x")) { closePanel(); return; }
    const rec = openRec;
    if (!rec) return;
    if (t.hasAttribute("data-cp") && rec.url) {
      copyText(rec.url).then((ok) => {
        t.classList.add("ok");
        setTimeout(() => t.classList.remove("ok"), 1200);
        showToast(ok ? "تم نسخ الرابط" : "فشل النسخ — المتصفح منع الوصول للحافظة", ok ? "good" : "bad");
      });
      return;
    }
    if (t.hasAttribute("data-dl")) sendVideo(rec, t);
  }

  function onPanelKey(e) {
    if (e.key === "Escape") { e.preventDefault(); closePanel(); }
  }

  async function sendVideo(rec, btn) {
    if (!rec.url) { setPanelMsg("لا يوجد رابط مباشر لهذا الفيديو — افتح البرنامج واستخدم فحص الصفحة", "bad"); return; }
    btn.disabled = true;
    setPanelMsg("إرسال إلى AFRAIM72…", "info");
    const res = await sendToBg({ type: "rpc", method: "add", params: { url: rec.url, referer: location.href, autoStart: true } });
    if (res.ok) {
      rec.sent = true;
      if (rec.pill) rec.pill.classList.add("sent");
      if (btn) btn.disabled = true;
      const launched = res.launch && res.launch.mechanism;
      const msg = (res.appWasRunning ? "أُضيف إلى قائمة التنزيل ✓" :
        launched ? ("شُغِّل البرنامج في التراي عبر " + (launched === "native" ? "afraim72.host" : "afraim72://show") + " و أُضيف الطلب ✓")
                 : "أُضيف إلى قائمة التنزيل ✓");
      setPanelMsg(msg, "good");
      showToast(msg, "good");
      closePanelSoon();
    } else {
      btn.disabled = false;
      // honest failure — show the server's / bridge's real reply
      setPanelMsg("فشل الإرسال — " + (res.message || "سبب غير معروف") + (res.unpaired ? " (البرنامج يعمل لكن التوكن مرفوض)" : ""), "bad");
      showToast("فشل الإرسال — " + (res.message || "سبب غير معروف"), "bad");
    }
  }

  function closePanelSoon() { setTimeout(closePanel, 1400); }

  /* ------------------------------------------------------------ toast */

  function showToast(text, kind) {
    ensureLayer();
    toastEl.hidden = false;
    toastEl.className = "toast " + (kind || "");
    toastEl.textContent = text;
    requestAnimationFrame(() => requestAnimationFrame(() => toastEl.classList.add("show")));
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastEl.classList.remove("show");
      setTimeout(() => { toastEl.hidden = true; }, 220);
    }, 2600);
  }

  /* --------------------------------------------------------- clipboard */

  async function copyText(text) {
    try { await navigator.clipboard.writeText(text); return true; }
    catch (_) {
      try {
        const ta = document.createElement("textarea");
        ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0";
        document.body.appendChild(ta); ta.select();
        const ok = document.execCommand && document.execCommand("copy");
        ta.remove();
        return !!ok;
      } catch (_) { return false; }
    }
  }

  /* ------------------------------------------------- popup data bridge */

  function pageVideos() {
    const out = [];
    for (const rec of tracked.values()) {
      const r = rec.el.getBoundingClientRect();
      out.push({
        id: rec.id,
        url: rec.url,
        kind: rec.kind,
        kindLabel: rec.kindLabel,
        qualities: rec.qualities,
        fileName: rec.fileName,
        w: Math.round(r.width), h: Math.round(r.height),
        visible: r.width >= MIN_W && r.height >= MIN_H,
        sent: rec.sent,
      });
    }
    return out;
  }

  function pageLinks() {
    const out = [];
    const seen = new Set();
    for (const el of walkDeep(document.documentElement || document)) {
      if (el.tagName !== "A") continue;
      const href = el.getAttribute("href") || "";
      if (!href || seen.has(href)) continue;
      seen.add(href);
      let abs = "";
      try { abs = new URL(href, location.href).href; } catch (_) { abs = href; }
      if (!/^(https?:|magnet:)/i.test(abs)) continue;
      const ext = (abs.match(/\.([a-z0-9]{2,5})(?:[?#]|$)/i) || [])[1] || (abs.startsWith("magnet:") ? "TOR" : "");
      out.push({ url: abs, ext: (ext || "").toUpperCase(), name: (el.textContent || "").trim().slice(0, 80) || fileNameOf(abs) || abs });
      if (out.length >= 300) break;
    }
    return out;
  }

  /* ------------------------------------------------------------ utils */

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }

  function sendToBg(msg) {
    return new Promise((resolve) => {
      try {
        const p = api.runtime.sendMessage(msg);
        if (p && typeof p.then === "function") p.then(resolve, (e) => resolve({ ok: false, message: String(e && e.message || e) }));
        else api.runtime.sendMessage(msg, (r) => {
          const e = api.runtime.lastError;
          resolve(e ? { ok: false, message: e.message } : r);
        });
      } catch (e) { resolve({ ok: false, message: String(e) }); }
    });
  }

  /* ------------------------------------------------- events + lifecycle */

  window.addEventListener("scroll", markDirty, { capture: true, passive: true });
  window.addEventListener("resize", markDirty, { passive: true });
  document.addEventListener("fullscreenchange", () => { markDirty(); scheduleRescan(); });
  setInterval(markDirty, 2500); // safety net for transform-driven player layouts

  mo.observe(document.documentElement || document, { childList: true, subtree: true });

  // 2.6: detection-list hook for a72_overlay.js — the overlay badge script reads the
  // SAME video elements this script tracks (falling back to its own scan when this
  // script did not run). Element identity, not copies, so badge anchoring is exact.
  window.__a72VideoElements = () => collectVideoElements();

  api.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (!msg || msg.type !== "a72-get-page-data") return false;
    scan(); // fresh data for the popup
    const payload = { type: "a72-page-data", videos: pageVideos(), links: pageLinks(), origin: location.origin };
    try { sendResponse(payload); } catch (_) { /* tab navigated mid-call */ }
    return false; // synchronous response
  });

  scan();
  schedulePlaceAllSoon();
})();
