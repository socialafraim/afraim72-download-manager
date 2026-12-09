/*!
 * AFRAIM72 Connector 2.4.1 — content script
 * Floating pill on video players (detect -> pulse -> sending -> done), the Full/Part
 * capture card, the "Sent to AFRAIM72" toast, and the real page scanner (links +
 * videos, including OPEN shadow roots) that feeds the popup tabs.
 * Owner laws: only the user can press the pill (isTrusted), nothing is ever faked,
 * the empty hand-off tab closes itself, pages cannot hide our surfaces.
 */
'use strict';

/* ---------------------------------------------------------------- svg bits */
const SVG_LOGO = '<svg viewBox="0 0 48 48" width="24" height="24" aria-hidden="true">' +
  '<defs>' +
  '<linearGradient id="a72gA" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5FB9F5"/><stop offset="1" stop-color="#155FC9"/></linearGradient>' +
  '<linearGradient id="a72gR" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#B7E0FC"/><stop offset="1" stop-color="#4E96EE"/></linearGradient>' +
  '</defs>' +
  '<path fill="url(#a72gA)" d="M24 2.5 45.5 45.5H36.4L24 18.9 11.6 45.5H2.5Z"/>' +
  '<g class="a72-arrow" fill="url(#a72gR)"><path d="M21.8 20h4.4v10.2h-4.4z"/><path d="M24 39.5 17.4 32h13.2Z"/></g></svg>';

const ICON_DL = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12m0 0 4.5-4.5M12 15l-4.5-4.5"/><path d="M4 17v2.5A1.5 1.5 0 0 0 5.5 21h13a1.5 1.5 0 0 0 1.5-1.5V17"/></svg>';
const ICON_QUEUE = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M4 6h16M4 12h16M4 18h10"/></svg>';
const ICON_CHECK = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>';
const ICON_X = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>';
const ICON_FULL = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="3"/><path d="M3 9.5h18"/></svg>';
const ICON_PART = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="3"/><path d="M9 5v14"/></svg>';

/* ---------------------------------------------------------------- state */
let ENABLED = true;
let pill = null, card = null, anchorVideo = null;
let hideUntil = 0;                    // per "hide ✕ for 5 minutes"
const sentUrls = new Set();           // never re-grab a video that already finished in the same player
const siteKey = location.host || 'file';
const STORE_PILL = 'a72pill:' + siteKey;
const STORE_HIDE = 'a72hide:' + siteKey;

/* pill look — synced from the app (Settings ▸ Browser integration ▸ "Floating button on videos")
   style: pill | tab · size: s | m | l · pos: br | tr | bl | tl */
let PILL_CFG = { style: 'pill', size: 'm', pos: 'br' };
function cfgGet(keys) {
  return new Promise(res => chrome.storage.local.get(keys, v => res(v || {})));
}
async function loadCfg() {
  const { cfg } = await cfgGet(['cfg']);
  if (cfg) {
    ENABLED = cfg.enabled !== false;
    if (cfg.pill && typeof cfg.pill === 'object') PILL_CFG = Object.assign({}, PILL_CFG, cfg.pill);
  }
}
chrome.storage.onChanged && chrome.storage.onChanged.addListener((changes, area) => {
  if (area !== 'local' || !changes.cfg) return;
  loadCfg().then(() => {
    if (!ENABLED) { unmountPill(); return; }
    if (pill) {
      pill.classList.toggle('a72-tab', PILL_CFG.style === 'tab');
      pill.classList.toggle('a72-s', PILL_CFG.size === 's');
      pill.classList.toggle('a72-l', PILL_CFG.size === 'l');
      const v = anchorVideo;
      if (v) { placePill(v); }
    }
  });
});

function el(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html != null) e.innerHTML = html;
  return e;
}
function fmtDur(s) {
  if (!isFinite(s) || s <= 0) return null;
  const m = Math.floor(s / 60), sec = Math.floor(s % 60);
  return m + ':' + String(sec).padStart(2, '0');
}
function parseDur(str) {
  const m = /^(\d{1,3}):(\d{1,2})(?:\.(\d{1,2}))?$/.exec((str || '').trim());
  if (!m) return null;
  const v = (+m[1]) * 60 + (+m[2]) + (m[3] ? (+m[3]) / (10 ** m[3].length) : 0);
  return isFinite(v) && v > 0 ? v : null;
}
function nameFromUrl(u) {
  try {
    const p = new URL(u).pathname.split('/').filter(Boolean).pop();
    return p ? decodeURIComponent(p) : null;
  } catch (e) { return null; }
}

/* ---------------------------------------------------------------- deep scan (open shadow roots) */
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

function collectVideos() {
  const vids = deepQueryAll('video').filter(v => {
    const src = v.currentSrc || v.src || (v.querySelector('source') && v.querySelector('source').src);
    if (!src || !/^(https?:|blob:)/i.test(src)) return false;
    const r = v.getBoundingClientRect();
    return r.width >= 120 && r.height >= 90;
  });
  // biggest visible player first
  vids.sort((a, b) => {
    const ra = a.getBoundingClientRect(), rb = b.getBoundingClientRect();
    return (rb.width * rb.height) - (ra.width * ra.height);
  });
  return vids.slice(0, 6).map(v => {
    const sources = [];
    const cur = v.currentSrc || v.src;
    if (cur && !cur.startsWith('blob:')) sources.push({ url: cur, label: (nameFromUrl(cur) || 'Current source') });
    for (const s of v.querySelectorAll('source')) {
      if (s.src && !s.src.startsWith('blob:')) {
        const q = (s.getAttribute('label') || s.getAttribute('title') ||
          (s.type || '').replace(/^video\//i, '').toUpperCase() ||
          (nameFromUrl(s.src) || 'Source ' + (sources.length + 1)));
        sources.push({ url: s.src, label: q });
      }
    }
    return {
      url: cur || (sources[0] && sources[0].url) || null,
      duration: isFinite(v.duration) ? v.duration : null,
      sources: sources.slice(0, 8)
    };
  }).filter(v => v.url);
}

/* ---------------------------------------------------------------- link classification (real, honest) */
const RE_VIDEO = /\.(mp4|mkv|webm|avi|mov|m4v|flv|ts|m3u8|mpd)(\?|#|$)/i;
const RE_TORRENT = /\.torrent(\?|#|$)/i;
const RE_FILE = /\.(zip|rar|7z|iso|exe|dmg|pkg|msi|gz|tgz|bz2|xz|pdf|docx?|xlsx?|pptx?|epub|apk|deb|rpm|bin|img|cab|tar)(\?|#|$)/i;

function classify(url) {
  if (/^magnet:/i.test(url)) return 'torrent';
  if (RE_TORRENT.test(url)) return 'torrent';
  if (RE_VIDEO.test(url)) return 'video';
  if (RE_FILE.test(url)) return 'file';
  return 'other';
}
function extBadge(url) {
  if (/^magnet:/i.test(url)) return 'MAGNET';
  const m = /\.([a-z0-9]{1,5})(\?|#|$)/i.exec(url);
  return (m ? m[1] : 'URL').toUpperCase().slice(0, 6);
}

function collectLinks() {
  const seen = new Set(), out = [];
  const push = (url, name) => {
    if (!url || seen.has(url)) return;
    if (!/^(https?|ftp|magnet):/i.test(url)) return;     // blob:/data:/javascript: are not real downloads
    if (/^magnet:/i.test(url) === false) {
      try { const p = new URL(url); if (p.pathname.endsWith('/')) return; } catch (e) { return; }
    }
    seen.add(url);
    out.push({ url, name: (name || nameFromUrl(url) || url).slice(0, 90), kind: classify(url), ext: extBadge(url) });
  };
  for (const a of deepQueryAll('a[href]')) push(a.href, (a.textContent || '').trim());
  for (const s of deepQueryAll('source[src]')) {
    if (/^(video|audio)/i.test(s.type || '') || RE_VIDEO.test(s.src)) push(s.src, nameFromUrl(s.src));
  }
  return out.slice(0, 200);
}

/* ---------------------------------------------------------------- toast ("Sent to AFRAIM72", spec §5) */
function toast(tone, title, line) {
  document.querySelectorAll('.a72-toast').forEach(t => t.remove());
  const t = el('div', 'a72-toast a72-root' + (tone ? ' a72-' + tone : ''));
  t.innerHTML = '<span class="a72-tick">' + (tone === 'bad' || tone === 'warn'
    ? '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M12 7v6m0 4h.01"/></svg>'
    : ICON_CHECK) + '</span>' +
    '<div><b></b><span></span></div>';
  t.querySelector('b').textContent = title;
  t.querySelector('span').textContent = line || '';
  document.documentElement.appendChild(t);
  setTimeout(() => { t.style.opacity = '0'; t.style.transform = 'translateY(6px)'; t.style.transition = 'all .3s'; }, 2300);
  setTimeout(() => t.remove(), 2700);
}

/* ---------------------------------------------------------------- the pill */
function pillStore() {
  try { return JSON.parse(localStorage.getItem(STORE_PILL) || '{}'); } catch (e) { return {}; }
}
function pillSave(v) {
  try { localStorage.setItem(STORE_PILL, JSON.stringify(v)); } catch (e) {}
}
function hiddenNow() {
  try { return (parseInt(localStorage.getItem(STORE_HIDE) || '0', 10) || 0) > Date.now(); }
  catch (e) { return false; }
}

function mountPill(video) {
  if (!ENABLED || hiddenNow() || sentUrls.has(video.currentSrc || video.src)) return;
  if (pill && anchorVideo === video) return;
  unmountPill();
  anchorVideo = video;

  const vid = video.currentSrc || video.src || '';
  const ext = extBadge(vid) === 'URL' ? 'VIDEO' : extBadge(vid);
  const dur = fmtDur(video.duration);

  pill = el('button', 'a72-pill a72-root' +
    (PILL_CFG.style === 'tab' ? ' a72-tab' : '') +
    (PILL_CFG.size === 's' ? ' a72-s' : PILL_CFG.size === 'l' ? ' a72-l' : ''));
  pill.type = 'button';
  pill.setAttribute('role', 'button');
  pill.setAttribute('aria-label', 'Download with AFRAIM72');
  pill.tabIndex = 0;
  pill.innerHTML = ICON_DL +
    '<span class="a72-txt">' + ext + (dur ? ' · ' + dur : '') + '</span>' +
    '<span class="a72-x" title="Hide for 5 minutes">' + ICON_X + '</span>';

  document.documentElement.appendChild(pill);
  placePill(video);
  requestAnimationFrame(() => pill && placePill(video));   // re-measure after first paint
  addEventListener('scroll', () => pill && placePill(video), { passive: true });
  addEventListener('resize', () => pill && placePill(video), { passive: true });

  /* state machine step: pulse is on by default (::before); user press only */
  pill.addEventListener('click', e => {
    if (!e.isTrusted) return;                      // pages cannot press it — only the user can
    if (e.target.closest('.a72-x')) return;
    openCard(video);
  });
  pill.addEventListener('keydown', e => {
    if (!e.isTrusted) return;
    if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); openCard(video); }
  });
  pill.querySelector('.a72-x').addEventListener('click', e => {
    if (!e.isTrusted) return;
    e.stopPropagation();
    try { localStorage.setItem(STORE_HIDE, String(Date.now() + 5 * 60 * 1000)); } catch (err) {}
    unmountPill();
  });

  /* drag to move (roadmap: movable, remembers its position per site) */
  let drag = null;
  pill.addEventListener('pointerdown', e => {
    if (!e.isTrusted || e.target.closest('.a72-x')) return;
    drag = { x: e.clientX, y: e.clientY, moved: false };
    pill.setPointerCapture && pill.setPointerCapture(e.pointerId);
  });
  pill.addEventListener('pointermove', e => {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
    const st = pillStore();
    st.dx = (st.dx || 0) + dx; st.dy = (st.dy || 0) + dy;
    drag.x = e.clientX; drag.y = e.clientY;
    pill.style.left = (pill.offsetLeft + dx) + 'px';
    pill.style.top = (pill.offsetTop + dy) + 'px';
    pill.style.right = 'auto'; pill.style.bottom = 'auto';
  });
  pill.addEventListener('pointerup', e => {
    if (!drag) return;
    if (drag.moved) {
      const st = pillStore();
      st.dx = (st.dx || 0); st.dy = (st.dy || 0);
      pillSave(st);
    } else {
      openCard(video);                             // a click without drag = open capture card
    }
    drag = null;
  });
}

function placePill(video) {
  if (!pill) return;
  const st = pillStore();
  const r = video.getBoundingClientRect();
  const pw = pill.offsetWidth || 44, ph = pill.offsetHeight || 34;
  const Y = window.scrollY, X = window.scrollX;
  const pos = PILL_CFG.pos || 'br';
  let left, top;
  if (pos === 'br') { left = r.right + X - pw - 22; top = r.bottom + Y - ph - 56; }
  else if (pos === 'tr') { left = r.right + X - pw - 22; top = r.top + Y + 22; }
  else if (pos === 'bl') { left = r.left + X + 22; top = r.bottom + Y - ph - 56; }
  else { left = r.left + X + 22; top = r.top + Y + 22; }
  pill.style.left = (left + (st.dx || 0)) + 'px';
  pill.style.top = (top + (st.dy || 0)) + 'px';
  pill.style.right = 'auto';
  pill.style.bottom = 'auto';
}

function unmountPill() {
  if (pill) { pill.remove(); pill = null; }
  if (card) { card.remove(); card = null; }
  anchorVideo = null;
}

/* ---------------------------------------------------------------- capture card (Full / Part + qualities) */
function openCard(video) {
  if (card) card.remove();
  const vid = video.currentSrc || video.src;
  const sources = collectVideoSources(video);
  const dur = video.duration;

  card = el('div', 'a72-card a72-root');
  const head = el('div', 'a72-ch');
  head.innerHTML = '<span class="a72-mark">' + SVG_LOGO + '</span><b>AFRAIM72</b>' +
    '<button class="a72-x2" title="Close">' + ICON_X + '</button>';

  const body = el('div', 'a72-cbody');

  /* Full / Part segmented tabs — Part uses the darker accent (roadmap #6) */
  const seg = el('div', 'a72-seg');
  seg.innerHTML =
    '<button class="a72-on" data-mode="full">' + ICON_FULL + 'Full video</button>' +
    '<button data-mode="part">' + ICON_PART + 'Part</button>';
  body.appendChild(seg);

  /* quality list — REAL sources only, sizes stay unknown (no invented numbers) */
  const fmts = el('div', 'a72-fmt-cards');
  sources.forEach((s, i) => {
    const f = el('button', 'a72-fmt' + (i === 0 ? ' on' : ''));
    f.type = 'button';
    f.innerHTML = '<div><b></b><span></span></div><span class="a72-ck">' + ICON_CHECK + '</span>';
    f.querySelector('b').textContent = s.label.slice(0, 46);
    f.querySelector('span').textContent = s.ext.toUpperCase() + (s.type ? ' · ' + s.type : '') || 'source';
    f.dataset.url = s.url;
    f.addEventListener('click', e => {
      if (!e.isTrusted) return;                    // pages cannot select for the user
      fmts.querySelectorAll('.a72-fmt').forEach(x => x.classList.remove('on'));
      f.classList.add('on');
    });
    fmts.appendChild(f);
  });
  if (!sources.length) {
    const f = el('div', 'a72-note');
    f.textContent = 'No direct video source found on this player yet — play the video once, then try again.';
    fmts.appendChild(f);
  }
  body.appendChild(fmts);

  /* Part (from -> to) */
  const trim = el('div', 'a72-trim');
  const finite = isFinite(dur) && dur > 0;
  trim.innerHTML =
    '<input class="a72-from" placeholder="0:00" aria-label="Start time">' +
    '<span class="a72-dash">—</span>' +
    '<input class="a72-to" placeholder="' + (finite ? fmtDur(dur) : 'end') + '" aria-label="End time">';
  body.appendChild(trim);
  const note = el('div', 'a72-note');
  note.textContent = finite
    ? 'Part sends the chosen range (from → to) to AFRAIM72 for a precise FFmpeg trim.'
    : 'This stream does not expose a duration — Part capture needs a seekable video.';
  body.appendChild(note);

  /* actions */
  const b1 = el('button', 'a72-btn pri');
  b1.innerHTML = ICON_DL + '<span>Download video</span>';
  const b2 = el('button', 'a72-btn gho');
  b2.innerHTML = ICON_QUEUE + '<span>Add to queue</span>';
  body.appendChild(b1); body.appendChild(b2);

  card.appendChild(head); card.appendChild(body);
  document.documentElement.appendChild(card);

  let mode = 'full';
  seg.addEventListener('click', e => {
    if (!e.isTrusted) return;
    const b = e.target.closest('button[data-mode]');
    if (!b) return;
    mode = b.dataset.mode;
    seg.querySelectorAll('button').forEach(x => x.classList.remove('a72-on', 'a72-partmode'));
    b.classList.add('a72-on');
    if (mode === 'part') b.classList.add('a72-partmode');
    trim.classList.toggle('a72-on', mode === 'part');
    if (mode === 'part') b1.classList.add('a72-partbtn'); else b1.classList.remove('a72-partbtn');
  });

  head.querySelector('.a72-x2').addEventListener('click', e => {
    if (!e.isTrusted) return;
    card.remove(); card = null;
  });

  function send(queue) {
    const sel = fmts.querySelector('.a72-fmt.on');
    const url = sel ? sel.dataset.url : vid;
    if (!url) { toast('bad', 'Nothing to send yet', 'Play the video once so the Connector can see the source.'); return; }
    const item = {
      url,
      kind: 'video',
      name: nameFromUrl(url) || (document.title || 'video').slice(0, 60),
      referer: location.href
    };
    if (mode === 'part') {
      const from = parseDur(trim.querySelector('.a72-from').value);
      const to = parseDur(trim.querySelector('.a72-to').value);
      if (from == null || to == null || to <= from) {
        toast('warn', 'Check the range', 'Enter a valid from → to range, like 0:12 → 3:40.');
        return;
      }
      item.part = { from: Math.round(from * 1000) / 1000, to: Math.round(to * 1000) / 1000 };
    }
    b1.disabled = b2.disabled = true;
    pillState('sending');
    chrome.runtime.sendMessage({ type: 'a72-send', item }, res => {
      b1.disabled = b2.disabled = false;
      res = res || {};
      if (res.ok && res.mode === 'bridge') {
        pillState('done');
        sentUrls.add(url);
        toast('ok', queue ? 'Added to queue' : 'Sent to AFRAIM72',
          item.name + (res.position ? ' — position ' + res.position : ''));
        setTimeout(() => { if (card) { card.remove(); card = null; } }, 900);
        setTimeout(() => pillState('detect'), 2600);
      } else if (res.ok && res.mode === 'protocol') {
        toast('warn', 'Opening AFRAIM72…',
          'The app starts and takes the link — if it cannot open, the browser finishes the download.');
        setTimeout(() => { if (card) { card.remove(); card = null; } }, 600);
      } else {
        pillState('detect');
        toast('bad', 'Could not send', res.error || 'The bridge refused the request.');
      }
    });
  }
  b1.addEventListener('click', e => { if (e.isTrusted) send(false); });
  b2.addEventListener('click', e => { if (e.isTrusted) send(true); });

  /* keep the card inside the viewport */
  requestAnimationFrame(() => {
    if (!card || !pill) return;
    const pr = pill.getBoundingClientRect();
    const cw = card.offsetWidth, ch = card.offsetHeight;
    let left = Math.min(Math.max(8, pr.right - cw), innerWidth - cw - 8);
    let top = pr.top - ch - 8;
    if (top < 8) top = Math.min(pr.bottom + 10, innerHeight - ch - 8);
    card.style.left = left + scrollX + 'px';
    card.style.top = top + scrollY + 'px';
    card.style.position = 'absolute';
  });
}

function collectVideoSources(video) {
  const cur = video.currentSrc || video.src;
  const out = [];
  if (cur && !cur.startsWith('blob:')) {
    const n = nameFromUrl(cur) || 'Current source';
    out.push({ url: cur, label: n, ext: extBadge(cur) === 'URL' ? 'VIDEO' : extBadge(cur), type: fmtDur(video.duration) ? 'duration ' + fmtDur(video.duration) : '' });
  }
  for (const s of video.querySelectorAll('source')) {
    if (!s.src || s.src.startsWith('blob:')) continue;
    const label = s.getAttribute('label') || s.getAttribute('title') ||
      (s.type || '').replace(/^video\//i, '').toUpperCase() || nameFromUrl(s.src) || ('Source ' + (out.length + 1));
    out.push({ url: s.src, label, ext: extBadge(s.src), type: (s.type || '').replace(/^video\//i, '') });
  }
  return out.slice(0, 8);
}

function pillState(state) {
  if (!pill) return;
  pill.classList.remove('a72-sending', 'a72-done');
  if (state === 'sending') pill.classList.add('a72-sending');
  if (state === 'done') pill.classList.add('a72-done');
}

/* ---------------------------------------------------------------- popup feed */
chrome.runtime.onMessage.addListener((msg, _s, reply) => {
  if (!msg) return;
  if (msg.type === 'a72-scan') {
    reply({
      ok: true,
      url: location.href,
      title: document.title,
      videos: collectVideos().map(v => ({
        url: v.url, duration: v.duration,
        sources: v.sources.map(s => ({ url: s.url, label: s.label }))
      })),
      links: collectLinks()
    });
    return;
  }
  if (msg.type === 'a72-toast') {
    toast(msg.tone || 'ok', msg.title || '', msg.line || '');
    return;
  }
  if (msg.type === 'a72-cfg') {
    ENABLED = msg.enabled !== false;
    if (!ENABLED) unmountPill();
  }
});

/* ---------------------------------------------------------------- boot + SPA watch */
function boot() {
  loadCfg().then(() => {
    chrome.runtime.sendMessage({ type: 'a72-hi' }, res => {
      res = res || {};
      ENABLED = res.enabled !== false;        // runtime answer wins (fresh from the bridge state)
      if (ENABLED) scan();
    });
  });
}
function scan() {
  if (!ENABLED) return;
  const vids = collectVideos();
  if (vids.length) {
    // attach to the biggest player; never re-grab one that already finished here
    const target = deepQueryAll('video').find(v =>
      (v.currentSrc || v.src) === vids[0].url) || null;
    if (target && !hiddenNow()) mountPill(target);
  }
}
let scanTimer = null;
const mo = new MutationObserver(() => {
  clearTimeout(scanTimer);
  scanTimer = setTimeout(scan, 500);
});
function startObserver() {
  try { mo.observe(document.documentElement, { childList: true, subtree: true }); } catch (e) {}
}
if (document.readyState === 'complete') { boot(); startObserver(); }
else addEventListener('load', () => { boot(); startObserver(); });
