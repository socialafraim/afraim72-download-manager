/*!
 * AFRAIM72 Connector 2.4.1 — popup logic (3 tabs, all data real)
 * Video + Page links scan the ACTUAL tab (content script, shadow roots included);
 * Downloads mirrors the engine through the signed bridge. Empty states are honest —
 * the popup never invents formats, sizes, speeds or rows (owner reality laws).
 */
'use strict';

/* ------------------------------------------------------------ helpers */
const $ = s => document.querySelector(s);
const $$ = s => Array.from(document.querySelectorAll(s));
const msg = (payload) => new Promise(res => chrome.runtime.sendMessage(payload, r => res(r || {})));
const MONO_MAX = 8;                                  // the signature 8-segment bar

function fmtSpeed(kbps) {
  if (!isFinite(kbps) || kbps <= 0) return '0.0 KB/s';
  const mbs = kbps / 1024;                           // engine speaks kbps (decimal kbit/s *8? documented: 2560 kbps = 2.5 MB/s)
  if (mbs >= 1024) return (mbs / 1024).toFixed(1).replace(/\.0$/, '') + ' GB/s';
  if (mbs >= 1) return mbs.toFixed(1).replace(/\.0$/, '') + ' MB/s';
  return Math.round(kbps / 8) < 1 ? '0 KB/s' : Math.round(kbps / 8) + ' KB/s';
}
function fmtDur(s) {
  if (!isFinite(s) || s <= 0) return null;
  const m = Math.floor(s / 60);
  return m + ':' + String(Math.floor(s % 60)).padStart(2, '0');
}
function parseDur(str) {
  const m = /^(\d{1,3}):(\d{1,2})(?:\.(\d{1,2}))?$/.exec((str || '').trim());
  if (!m) return null;
  const v = (+m[1]) * 60 + (+m[2]) + (m[3] ? (+m[3]) / (10 ** m[3].length) : 0);
  return isFinite(v) && v > 0 ? v : null;
}
function pct01(p) {
  if (p == null || !isFinite(p)) return 0;
  return p <= 1 ? p : p / 100;
}
function toast(tone, text) {
  const w = $('#toastWrap');
  w.innerHTML = '';
  const t = document.createElement('div');
  t.className = 'toast' + (tone === 'g' ? ' g' : tone === 'w' ? ' w' : '');
  t.innerHTML = '<span class="tick"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg></span><div></div>';
  t.querySelector('div').textContent = text;
  w.appendChild(t);
  setTimeout(() => t.classList.add('out'), 2100);
  setTimeout(() => t.remove(), 2500);
}

/* ------------------------------------------------------------ state */
let STATE = { enabled: true, bridge: { connected: false, port: null, version: null, reason: 'not-probed' } };
let SCAN = null;                                     // {videos, links, url, title}
let chipFilter = 'all';
let filterText = '';
const selected = new Set();                          // selected link urls
let dlTimer = null;

/* ------------------------------------------------------------ status strip (real states only) */
function renderStrip() {
  const s = $('#strip'), b = STATE.bridge;
  s.classList.remove('on', 'off', 'warn');
  $('#stripPort').textContent = '';
  if (b.connected) {
    s.classList.add('on');
    $('#stripTxt').textContent = 'Bridge connected';
    $('#stripPort').textContent = '127.0.0.1:' + (b.port || '') + (b.version ? ' · v' + b.version : '');
  } else if (b.reason === 'pairing-closed' || b.reason === 'bad-signature' || b.reason === 'rejected-origin') {
    s.classList.add('warn');
    $('#stripTxt').textContent = b.reason === 'pairing-closed'
      ? 'Bridge found · pairing closed'
      : 'Bridge found · token rejected';
  } else {
    s.classList.add('off');
    $('#stripTxt').textContent = 'Bridge · not connected';
  }
}

async function refreshState() {
  const r = await msg({ type: 'a72-hi' });
  STATE = Object.assign({ enabled: true, bridge: { connected: false, reason: 'not-probed' } }, r);
  $('#tglMaster').classList.toggle('on', STATE.enabled);
  $('#tglMaster').setAttribute('aria-checked', String(STATE.enabled));
  renderStrip();
}

/* ------------------------------------------------------------ tabs */
$('#tabs').addEventListener('click', e => {
  const b = e.target.closest('button[data-tab]');
  if (!b) return;
  $$('#tabs button').forEach(x => x.classList.toggle('on', x === b));
  $$('.ebody').forEach(x => x.classList.remove('on'));
  $('#body-' + b.dataset.tab).classList.add('on');
  if (b.dataset.tab === 'dl') startDlPoll(); else stopDlPoll();
  if (b.dataset.tab !== 'dl') scanTab();
});
function stopDlPoll() { if (dlTimer) { clearInterval(dlTimer); dlTimer = null; } }
addEventListener('unload', stopDlPoll);

/* ------------------------------------------------------------ master toggle */
function flipToggle() {
  const on = !STATE.enabled;
  STATE.enabled = on;
  $('#tglMaster').classList.toggle('on', on);
  $('#tglMaster').setAttribute('aria-checked', String(on));
  msg({ type: 'a72-set', patch: { enabled: on } });
  toast('g', on ? 'Capture enabled — the pill and the menu are back.' : 'Capture disabled — pages are left untouched.');
}
$('#tglMaster').addEventListener('click', flipToggle);
$('#tglMaster').addEventListener('keydown', e => {
  if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); flipToggle(); }
});

/* ------------------------------------------------------------ retry / open */
$('#btnRetry').addEventListener('click', async () => {
  $('#stripTxt').textContent = 'Verifying bridge… HMAC handshake';
  const r = await msg({ type: 'a72-reconnect' });
  STATE.bridge = Object.assign({}, STATE.bridge, r);
  renderStrip();
  toast(r.connected ? 'g' : 'w', r.connected
    ? 'Connected · HMAC bridge verified — port ' + r.port
    : 'Not connected · ' + humanReason(r.reason));
});
$('#btnOpenApp').addEventListener('click', async () => {
  await msg({ type: 'a72-open-app' });
  toast('g', 'Opening AFRAIM72 main window…');
});
function humanReason(r) {
  return ({
    'no-bridge': 'no bridge on port 7272–7290',
    'pairing-closed': 'pairing window closed — open Settings ▸ Browser integration ▸ Pair a browser',
    'bad-signature': 'token rejected — re-pair the browser',
    'rejected-origin': 'origin rejected by the bridge',
    'not-probed': 'not probed yet'
  }[r]) || (r || 'bridge offline');
}

/* ------------------------------------------------------------ tab scan (video + links, real page) */
function queryActiveTab() {
  // callback style — chrome.* is callback-only on Firefox MV2
  return new Promise(res => chrome.tabs.query({ active: true, currentWindow: true },
    tabs => res((tabs && tabs[0]) || null)));
}
async function scanTab() {
  const tab = await queryActiveTab();
  if (!tab || tab.id == null) return;
  let r = null;
  try { r = await new Promise(res => chrome.tabs.sendMessage(tab.id, { type: 'a72-scan' }, x => res(x))); }
  catch (e) { r = null; }
  SCAN = (r && r.ok) ? r : null;
  renderVideoTab();
  renderLinksTab();
}

/* ------------------------------------------------------------ TAB 1 · Video */
let pickedVideo = null, pickedSource = null;
function renderVideoTab() {
  const wrap = $('#vidWrap'), empty = $('#vidEmpty');
  const vids = (SCAN && SCAN.videos) || [];
  if (!vids.length) {
    wrap.style.display = 'none'; empty.style.display = 'flex';
    $('#btnVidDl').disabled = $('#btnVidQ').disabled = true;
    pickedVideo = pickedSource = null;
    return;
  }
  empty.style.display = 'none'; wrap.style.display = 'block';
  pickedVideo = vids[0];
  try { $('#vidTitle').textContent = new URL(SCAN.url).hostname; } catch (e) { $('#vidTitle').textContent = SCAN.title || 'Video'; }
  const d = fmtDur(pickedVideo.duration);
  $('#vidSub').textContent = (d ? 'duration ' + d + ' · ' : '') + 'real sources from the page';

  const cards = $('#fmtCards');
  cards.innerHTML = '';
  const srcs = pickedVideo.sources.length ? pickedVideo.sources : [{ url: pickedVideo.url, label: 'Current source' }];
  srcs.forEach((s, i) => {
    const f = document.createElement('button');
    f.type = 'button';
    f.className = 'fmt' + (i === 0 ? ' on' : '');
    f.innerHTML = '<div><b></b><span></span></div><span class="ck"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg></span>';
    f.querySelector('b').textContent = s.label.slice(0, 44);
    const m = /\.([a-z0-9]{1,5})(\?|#|$)/i.exec(s.url || '');
    f.querySelector('span').textContent = (m ? m[1].toUpperCase() : 'SOURCE') + ' · direct link';
    f.dataset.url = s.url;
    f.addEventListener('click', () => {
      $$('#fmtCards .fmt').forEach(x => x.classList.remove('on'));
      f.classList.add('on');
      pickedSource = f.dataset.url;
    });
    cards.appendChild(f);
  });
  pickedSource = srcs[0].url;

  const finite = isFinite(pickedVideo.duration) && pickedVideo.duration > 0;
  $('#vidTrim').style.display = finite ? 'flex' : 'none';
  if (finite) $('#trimTo').placeholder = fmtDur(pickedVideo.duration);
  $('#btnVidDl').disabled = $('#btnVidQ').disabled = false;
}

function videoItem(queue) {
  const item = {
    url: pickedSource || (pickedVideo && pickedVideo.url),
    kind: 'video',
    name: null, referer: SCAN ? SCAN.url : undefined
  };
  try { item.name = decodeURIComponent(new URL(item.url).pathname.split('/').pop()) || null; } catch (e) {}
  const from = parseDur($('#trimFrom').value), to = parseDur($('#trimTo').value);
  if (from != null && to != null && to > from) item.part = { from, to };
  return { item, queue };
}
$('#btnVidDl').addEventListener('click', () => sendOne(videoItem(false)));
$('#btnVidQ').addEventListener('click', () => sendOne(videoItem(true)));

async function sendOne({ item, queue }) {
  const r = await msg({ type: 'a72-send', item });
  if (r.ok && r.mode === 'bridge') {
    toast('g', (queue ? 'Sent to queue' : 'Sent to AFRAIM72') +
      (r.position ? ' — position ' + r.position : '') + ' · ' + (item.name || 'link'));
  } else if (r.ok && r.mode === 'protocol') {
    toast('w', 'Opening AFRAIM72… the app starts and takes the link.');
  } else {
    toast('w', 'Could not send · ' + (r.error || 'bridge refused'));
  }
}

/* ------------------------------------------------------------ TAB 2 · Page links */
const CHIP_KINDS = [
  ['all', 'All'], ['video', 'Video'], ['file', 'Files'], ['torrent', 'Torrents'], ['other', 'Other']
];
function renderLinksTab() {
  const links = (SCAN && SCAN.links) || [];
  const counts = { all: links.length, video: 0, file: 0, torrent: 0, other: 0 };
  links.forEach(l => counts[l.kind] = (counts[l.kind] || 0) + 1);

  const chips = $('#chips');
  chips.innerHTML = '';
  CHIP_KINDS.forEach(([k, label]) => {
    if (k !== 'all' && counts[k] === 0) return;              // honest chips only — no zero clutter
    const c = document.createElement('button');
    c.type = 'button';
    c.className = 'countchip' + (chipFilter === k ? ' on' : '');
    c.innerHTML = label + ' <span class="cn num"></span>';
    c.querySelector('.cn').textContent = counts[k];
    c.addEventListener('click', () => { chipFilter = k; renderLinksTab(); });
    chips.appendChild(c);
  });
  if (!chips.children.length) {
    const c = document.createElement('span');
    c.style.cssText = 'font-size:10.5px;color:var(--txt3)';
    c.textContent = 'No downloadable links found on this page yet.';
    chips.appendChild(c);
  }

  const list = $('#linkList');
  list.innerHTML = '';
  const ft = filterText.toLowerCase();
  const shown = links.filter(l =>
    (chipFilter === 'all' || l.kind === chipFilter) &&
    (!ft || l.name.toLowerCase().includes(ft) || l.url.toLowerCase().includes(ft)));
  shown.forEach(l => {
    const row = document.createElement('div');
    row.className = 'linkrow' + (selected.has(l.url) ? ' sel' : '');
    row.innerHTML = '<span class="ext-badge"></span><b></b><span class="num">—</span>' +
      '<button class="cp" title="Copy link"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="12" height="12" rx="2.5"/><path d="M5 15H4.5A1.5 1.5 0 0 1 3 13.5v-9A1.5 1.5 0 0 1 4.5 3h9A1.5 1.5 0 0 1 15 4.5V5"/></svg></button>';
    row.querySelector('.ext-badge').textContent = l.ext;
    row.querySelector('b').textContent = l.name;
    // sizes stay "—" unless the page itself provided one — nothing is invented
    row.title = l.url;
    row.querySelector('.cp').addEventListener('click', async e => {
      e.stopPropagation();
      const btn = e.currentTarget;
      try { await navigator.clipboard.writeText(l.url); } catch (err) { return; }
      btn.classList.add('ok');
      toast('g', 'Link copied — AFRAIM72 probes it the moment you paste it');
      setTimeout(() => btn.classList.remove('ok'), 1200);
    });
    row.addEventListener('click', () => {
      if (selected.has(l.url)) selected.delete(l.url); else selected.add(l.url);
      row.classList.toggle('sel');
      syncSelRow(shown);
    });
    list.appendChild(row);
  });

  const tgl = $('#tglAll');
  const allSel = shown.length > 0 && shown.every(l => selected.has(l.url));
  tgl.classList.toggle('on', allSel);
  tgl.setAttribute('aria-checked', String(allSel));
  $('#selAllTxt').textContent = 'Select all (' + shown.length + ')';
  tgl.onclick = () => {
    const on = !allSel;
    shown.forEach(l => on ? selected.add(l.url) : selected.delete(l.url));
    renderLinksTab();
  };
  syncSelRow(shown);
}
function syncSelRow(shown) {
  const n = (shown || []).filter(l => selected.has(l.url)).length;
  $('#sendSelTxt').textContent = 'Send selected (' + n + ')';
  $('#btnSendSel').disabled = n === 0;
}
$('#linkFilter').addEventListener('input', e => { filterText = e.target.value; renderLinksTab(); });
$('#btnSendSel').addEventListener('click', async () => {
  const links = (SCAN && SCAN.links) || [];
  const urls = links.map(l => l.url).filter(u => selected.has(u));
  if (!urls.length) return;
  let okBridge = 0, okProto = 0, fail = 0;
  for (const u of urls) {
    const r = await msg({ type: 'a72-send', item: { url: u, kind: (SCAN.links.find(l => l.url === u) || {}).kind || 'link', referer: SCAN.url } });
    if (r.ok && r.mode === 'bridge') okBridge++;
    else if (r.ok) okProto++; else fail++;
  }
  selected.clear();
  renderLinksTab();
  if (okBridge) toast('g', 'Sent ' + okBridge + ' link' + (okBridge > 1 ? 's' : '') + ' to AFRAIM72');
  if (okProto) toast('w', 'Opening AFRAIM72 for ' + okProto + ' link' + (okProto > 1 ? 's' : '') + '…');
  if (fail) toast('w', fail + ' link' + (fail > 1 ? 's' : '') + ' refused by the bridge');
});

/* ------------------------------------------------------------ TAB 3 · Downloads (live) */
function startDlPoll() {
  renderQueue();
  stopDlPoll();
  dlTimer = setInterval(renderQueue, 2000);
}
async function renderQueue() {
  const r = await msg({ type: 'a72-queue' });
  const off = $('#dlOffline'), panel = $('#dlPanel'), empty = $('#dlEmpty'), acts = $('#dlActs');
  if (!r.ok) {
    off.style.display = 'flex'; panel.style.display = 'none'; empty.style.display = 'none'; acts.style.display = 'none';
    if (r.reason === 'pairing-closed') {
      $('#dlOffTitle').textContent = 'Pairing is closed';
      $('#dlOffSub').textContent = 'Open AFRAIM72 ▸ Settings ▸ Browser integration ▸ Pair a browser, then press Retry.';
    } else if (r.reason === 'bad-signature' || r.reason === 'rejected-origin') {
      $('#dlOffTitle').textContent = 'Bridge token rejected';
      $('#dlOffSub').textContent = 'The bridge is running but rejected this browser — press Retry to re-pair.';
    } else {
      $('#dlOffTitle').textContent = "AFRAIM72 isn't running";
      $('#dlOffSub').textContent = 'Start the app — the Connector pairs automatically and this list goes live.';
    }
    renderStrip();
    return;
  }
  off.style.display = 'none';
  renderStrip();
  const items = r.items || [];
  if (!items.length) {
    panel.style.display = 'none'; empty.style.display = 'flex'; acts.style.display = 'none';
    return;
  }
  empty.style.display = 'none'; panel.style.display = 'flex'; acts.style.display = 'flex';
  panel.innerHTML = '';
  items.slice(0, 14).forEach(it => {
    const p = pct01(it.percent);
    const row = document.createElement('div');
    row.className = 'dlrow';
    row.innerHTML =
      '<div class="l1"><b></b><span class="pct num"></span><span class="spd num"></span></div>' +
      '<div class="seg8">' + '<i></i>'.repeat(MONO_MAX) + '</div>';
    row.querySelector('b').textContent = it.name || 'download';
    row.querySelector('.pct').textContent = Math.round(p * 100) + '%';
    row.querySelector('.spd').textContent = fmtSpeed(it.kbps);
    const segs = row.querySelectorAll('.seg8 i');
    let on = 0, activeIdx = -1;
    if (it.seg && isFinite(it.seg.total) && it.seg.total > 0) {
      on = Math.round(MONO_MAX * (it.seg.done / it.seg.total));
      if ((it.seg.active || 0) > 0) activeIdx = Math.min(on, MONO_MAX - 1);
    } else {
      on = Math.round(MONO_MAX * p);
      if ((it.state || 'active') === 'active' && on > 0 && on < MONO_MAX) activeIdx = on;
    }
    segs.forEach((sg, ix) => {
      if (ix < on) sg.className = 'on';
      if (activeIdx >= 0 && ix === activeIdx) sg.className = 'on act';
    });
    panel.appendChild(row);
  });
}
$('#btnPauseAll').addEventListener('click', async () => {
  const r = await msg({ type: 'a72-pause-all' });
  toast(r.ok ? 'g' : 'w', r.ok ? 'All downloads paused' : 'The engine refused the pause');
  renderQueue();
});
$('#btnResumeAll').addEventListener('click', async () => {
  const r = await msg({ type: 'a72-resume-all' });
  toast(r.ok ? 'g' : 'g', r.ok ? 'All downloads resumed' : 'The engine refused the resume');
  renderQueue();
});

/* ------------------------------------------------------------ boot */
refreshState().then(scanTab);
