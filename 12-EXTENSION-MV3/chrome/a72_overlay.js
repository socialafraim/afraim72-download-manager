/*!
 * AFRAIM72 Connector 2.6.0 — R10 video overlay
 * Senses every <video> on the page (open shadow roots included) and mounts one
 * smooth badge ABOVE each visible video.
 * Owner laws: only real user clicks (isTrusted), nothing faked, empty sources never sent.
 */
'use strict';

/* ---------------------------------------------------------------- svg bits (visual language reused from 7-EXT content.js)
   The logo gradients get a unique id per badge so many badges — or the single pill
   of another connector build loaded beside us — can never collide on element ids. */
let logoSeq = 0;
function svgLogo() {
  const n = ++logoSeq, ga = 'a72ovlA' + n, gr = 'a72ovlR' + n;
  return '<svg viewBox="0 0 48 48" width="24" height="24" aria-hidden="true">' +
    '<defs>' +
    '<linearGradient id="' + ga + '" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5FB9F5"/><stop offset="1" stop-color="#155FC9"/></linearGradient>' +
    '<linearGradient id="' + gr + '" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#B7E0FC"/><stop offset="1" stop-color="#4E96EE"/></linearGradient>' +
    '</defs>' +
    '<path fill="url(#' + ga + ')" d="M24 2.5 45.5 45.5H36.4L24 18.9 11.6 45.5H2.5Z"/>' +
    '<g fill="url(#' + gr + ')"><path d="M21.8 20h4.4v10.2h-4.4z"/><path d="M24 39.5 17.4 32h13.2Z"/></g></svg>';
}

const ICON_CHECK = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>';
const ICON_X = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>';

/* ---------------------------------------------------------------- state */
const MAX_BADGES = 8;                    // hard cap — biggest real players first
const MIN_W = 200, MIN_H = 120;          // badges go on real players, not tiny inline previews
const SITE = location.host || 'file';
const STORE_HIDE = 'a72hide:' + SITE;    // per-site hide key: a future timestamp = stay hidden until then

let ENABLED = true;
let HIDE_UNTIL = 0;
const badgeOf = new WeakMap();           // video -> badge record; re-scan reuses the same badge element
const live = new Set();                  // enumerable companion of the WeakMap (a WeakMap itself is not iterable)

/* ---------------------------------------------------------------- cfg — same storage contract as 7-EXT content.js loadCfg() */
function cfgGet(keys) {
  return new Promise(res => {
    try { chrome.storage.local.get(keys, v => res(v || {})); } catch (e) { res({}); }
  });
}
function numOf(v) {
  const n = parseInt(v, 10);
  return isFinite(n) && n > 0 ? n : 0;
}
function hiddenNow() { return HIDE_UNTIL > Date.now(); }

async function loadCfg() {
  const vals = await cfgGet(['cfg', STORE_HIDE]);
  const cfg = vals && vals.cfg;
  if (cfg) ENABLED = cfg.enabled !== false;      // honored exactly like 7-EXT: cfg = { enabled:true, pill:{pos...} }
  // (cfg.pill positions the single floating pill; the overlay badge is per-video and
  //  always sits ABOVE its player, so pill.pos intentionally does not apply here.)
  HIDE_UNTIL = numOf(vals && vals[STORE_HIDE]);
}

if (chrome.storage && chrome.storage.onChanged) chrome.storage.onChanged.addListener((changes, area) => {
  if (area !== 'local') return;
  if (changes.cfg || changes[STORE_HIDE]) {
    loadCfg().then(() => {
      if (!ENABLED || hiddenNow()) unmountAll(); else scan();
    });
  }
});

/* ---------------------------------------------------------------- tiny helpers */
function nameFromUrl(u) {
  try {
    const p = new URL(u).pathname.split('/').filter(Boolean).pop();
    return p ? decodeURIComponent(p) : null;
  } catch (e) { return null; }
}

/* ---------------------------------------------------------------- deep scan (open shadow roots — same technique as 7-EXT) */
function deepQueryAll(selector) {
  const out = [];
  const walk = root => {
    let list = [];
    try { list = root.querySelectorAll(selector); } catch (e) { list = []; }
    for (const n of list) out.push(n);
    // descend into OPEN shadow roots (x.com / facebook / instagram players)
    let all = [];
    try { all = root.querySelectorAll('*'); } catch (e) { all = []; }
    for (const n of all) if (n.shadowRoot) walk(n.shadowRoot);
  };
  walk(document);
  return out;
}

/* ---------------------------------------------------------------- collect: real players only, biggest first, max 8 */
function collectVideos() {
  const vids = deepQueryAll('video').filter(v => {
    const src = v.currentSrc || v.src || (v.querySelector('source') && v.querySelector('source').src);
    if (!src || !/^(https?:|blob:)/i.test(src)) return false;   // http(s) + blob: — blob: never disqualifies
    const r = v.getBoundingClientRect();
    return r.width >= MIN_W && r.height >= MIN_H;               // visible rect — real players only
  });
  vids.sort((a, b) => {
    const ra = a.getBoundingClientRect(), rb = b.getBoundingClientRect();
    return (rb.width * rb.height) - (ra.width * ra.height);     // biggest visible player first
  });
  return vids.slice(0, MAX_BADGES);
}

/* best source: currentSrc (if not blob:) -> src -> first <source> src (non-blob) -> blob: as last resort */
function bestSourceOf(v) {
  const cur = v.currentSrc || '';
  const own = v.src || '';
  let fromSource = '';
  for (const s of v.querySelectorAll('source')) { if (s.src) { fromSource = s.src; break; } }
  const direct = [cur, own, fromSource].find(u => u && !/^blob:/i.test(u));
  return direct || cur || own || fromSource || '';
}

/* the exact a72-send item shape the popup/background expect */
function buildItem(v) {
  const best = bestSourceOf(v);
  if (!best) return null;                        // owner law: empty sources are never sent
  const sources = [];
  const cur = v.currentSrc || v.src;
  if (cur && !/^blob:/i.test(cur)) sources.push({ url: cur, label: nameFromUrl(cur) || 'Current source' });
  for (const s of v.querySelectorAll('source')) {
    if (s.src && !/^blob:/i.test(s.src)) {
      const label = s.getAttribute('label') || s.getAttribute('title') ||
        (s.type || '').replace(/^video\//i, '').toUpperCase() ||
        nameFromUrl(s.src) || ('Source ' + (sources.length + 1));
      sources.push({ url: s.src, label });
    }
  }
  if (!sources.length && /^blob:/i.test(best)) {
    sources.push({ url: best, label: 'In-page stream (blob)' });  // honest last resort, never dropped
  }
  const item = {
    url: best,
    name: nameFromUrl(best) || ('video-' + Date.now()),
    kind: 'video',
    sources: sources.slice(0, 8)
  };
  try { item.referer = location.href; } catch (e) {}
  return item;
}

/* ---------------------------------------------------------------- one badge per video, mounted above the player */
function makeBadge(video) {
  const b = document.createElement('button');
  b.type = 'button';
  b.className = 'a72-ovl';
  b.setAttribute('aria-label', 'Download with AFRAIM72');
  b.title = 'Download with AFRAIM72';
  b.innerHTML = '<span class="a72-ovl-body">' +
    '<span class="a72-ovl-logo">' + svgLogo() + '</span>' +
    '<span class="a72-ovl-mark" aria-hidden="true"></span>' +
    '</span>';
  const rec = { el: b, video, busy: false, state: 'idle' };
  b.addEventListener('click', e => {
    if (!e.isTrusted) return;                    // owner law: pages cannot press it — only the user can
    sendFrom(rec);
  });
  (document.body || document.documentElement).appendChild(b);
  place(rec);
  enter(b);                                      // double rAF entrance (opacity 0 -> 1, translateY(6px) -> 0)
  return rec;
}

/* position:fixed — computed from getBoundingClientRect() + scroll offsets; never any layout shift */
function place(rec) {
  const r = rec.video.getBoundingClientRect();
  const b = rec.el;
  const bw = b.offsetWidth || 40;
  b.style.left = (r.left + window.scrollX + Math.max(0, (r.width - bw) / 2)) + 'px';
  b.style.top = (r.top + window.scrollY - 6) + 'px';   // CSS translateY(-100%) lifts it above; 6px gap
}

/* entrance: two rAFs so the initial styles are painted before the transition starts */
function enter(b) {
  b.classList.remove('a72-ovl-in');
  requestAnimationFrame(() => requestAnimationFrame(() => b.classList.add('a72-ovl-in')));
}

/* badge state machine: idle -> sending (pulse) -> ok (green check) / err (red x) -> idle after 1.2s */
function setState(rec, st) {
  rec.state = st;
  const b = rec.el;
  b.classList.remove('a72-ovl-sending', 'a72-ovl-ok', 'a72-ovl-err');
  if (st === 'sending') b.classList.add('a72-ovl-sending');
  if (st === 'ok') {
    b.classList.add('a72-ovl-ok');
    b.querySelector('.a72-ovl-mark').innerHTML = ICON_CHECK;
  }
  if (st === 'err') {
    b.classList.add('a72-ovl-err');
    b.querySelector('.a72-ovl-mark').innerHTML = ICON_X;
  }
}

function revertSoon(rec) {
  setTimeout(() => { rec.busy = false; setState(rec, 'idle'); }, 1200);
}

/* ---------------------------------------------------------------- send flow — the same a72-send contract as popup.js */
function sendFrom(rec) {
  if (rec.busy) return;
  const item = buildItem(rec.video);
  if (!item || !item.url) {                      // owner law: empty sources never sent
    setState(rec, 'err');
    revertSoon(rec);
    return;
  }
  rec.busy = true;
  setState(rec, 'sending');                      // pulse while the bridge answers
  let settled = false;
  const finish = r => {
    if (settled) return;
    settled = true;
    let err = null;
    try { err = chrome.runtime.lastError; } catch (e) { err = e; }   // must be read to keep Chrome quiet
    setState(rec, (!err && r && r.ok) ? 'ok' : 'err');
    revertSoon(rec);                             // green/red for 1.2s, then back to idle
  };
  try {
    chrome.runtime.sendMessage({ type: 'a72-send', item }, finish);
  } catch (e) { finish(null); }                  // extension context gone -> honest error state
  setTimeout(() => finish(null), 8000);          // belt-and-braces: never leave a badge pulsing forever
}

/* ---------------------------------------------------------------- scan: reuse badges (WeakMap), drop orphans */
function scan() {
  if (!ENABLED || hiddenNow()) { unmountAll(); return; }
  const vids = collectVideos();
  const keep = new Set(vids);
  for (const rec of Array.from(live)) {
    if (!keep.has(rec.video) || !rec.video.isConnected) {
      rec.el.remove();                           // badge leaves the DOM together with its video
      live.delete(rec);
      badgeOf.delete(rec.video);                 // fresh badge if the video ever returns
    }
  }
  for (const v of vids) {
    let rec = badgeOf.get(v);
    if (!rec) { rec = makeBadge(v); badgeOf.set(v, rec); live.add(rec); }
    if (!rec.el.isConnected) {                   // re-mounted video: reattach and replay the entrance
      (document.body || document.documentElement).appendChild(rec.el);
      enter(rec.el);
    }
    place(rec);
  }
}

function unmountAll() {
  for (const rec of Array.from(live)) {
    rec.el.remove();
    badgeOf.delete(rec.video);
    live.delete(rec);
  }
}

/* ---------------------------------------------------------------- reposition on scroll/resize (rAF-throttled, passive) */
let rafPending = false;
function reposition() {
  if (rafPending) return;
  rafPending = true;
  requestAnimationFrame(() => {
    rafPending = false;
    for (const rec of Array.from(live)) place(rec);
  });
}
addEventListener('scroll', reposition, { passive: true });
addEventListener('resize', reposition, { passive: true });

/* ---------------------------------------------------------------- DOM watch (debounced 400ms) — no per-video media events */
let scanTimer = null;
const mo = new MutationObserver(() => {
  clearTimeout(scanTimer);
  scanTimer = setTimeout(scan, 400);
});
function startObserver() {
  try { mo.observe(document.documentElement, { childList: true, subtree: true }); } catch (e) {}
}

/* ---------------------------------------------------------------- boot */
function boot() {
  loadCfg().then(() => { if (ENABLED && !hiddenNow()) scan(); });
  startObserver();
}
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', boot, { once: true });
} else {
  boot();
}
