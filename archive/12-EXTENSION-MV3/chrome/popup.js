/*!
 * AFRAIM72 Connector 2.5 — popup logic (REAL build of §15 — v2.10 round, owner word «اعملهم»)
 *
 * Video + Page links scan the ACTUAL tab (activeTab + chrome.scripting injection — no content
 * script, no <all_urls>, §0). Downloads mirror the engine through the signed bridge — LIVE ONLY:
 * offline shows the honest offline state, empty shows the honest empty state; the popup never
 * invents formats, sizes, speeds or rows (§15.12-15/16, owner reality laws).
 * States are the five honest strip states of §15.2-2 (four literal pairs + the unpaired-CTA strip); pairing wizard screens 2/3 of §15.6.
 */
'use strict';

/* ------------------------------------------------------------ helpers */
const $ = s => document.querySelector(s);
const $$ = s => Array.from(document.querySelectorAll(s));
const msg = (payload) => new Promise(res => chrome.runtime.sendMessage(payload, r => res(r || {})));
const MONO_MAX = 8;                                  // the signature 8-segment bar

function fmtSpeed(kbps) {
  if (!isFinite(kbps) || kbps <= 0) return '0.0 KB/s';
  const mbs = kbps / 1024;                           // 2560 kbps must display as 2.5 MB/s (BRIDGE-API §4)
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
let STATE = { enabled: true, bridge: { state: 'off', reason: 'not-probed', port: null, version: null, paired: false, connected: false }, perms: {} };
let SCAN = null;                                     // {videos, links, url, title}
let chipFilter = 'all';
let filterText = '';
let capturing = false;
const selected = new Set();                          // selected link urls
let dlTimer = null;

/* ------------------------------------------------------------ the five honest strip states (§15.2-2)
 * The «five states» of §15.2-2 = the FOUR literal strip pairs below (connected / verifying /
 * warn / off) + the fifth presentation state: the unpaired CTA strip of §15.3 («أضف AFRAIM72
 * إلى متصفحي») rendered before pairing exists. v2.10-R3 (m-1) documents this so nobody
 * counts four pairs and calls the spec wrong. */
const STRIP_TEXTS = {
  connected: ['متصل · تم التحقق من جسر HMAC', 'Connected · HMAC bridge verified'],
  verifying: ['جارٍ التحقق من الجسر… مصافحة HMAC', 'Verifying bridge… HMAC handshake'],
  warn:      ['تم العثور على جسر · تم رفض الرمز — أعد اقتران المتصفح', 'Bridge found · token rejected — re-pair'],
  off:       ['جسر · غير متصل', 'Bridge · not connected']
};
const REASONS = {
  'pairing-closed': 'pairing-closed',
  'bad-signature': 'bad-signature',
  'rejected-origin': 'origin-denied',
  'no-bridge': 'no-bridge-on-7272..7290',
  'unreachable': 'no-answer',
  'host-permission-needed': 'host-permission-missing',
  'not-probed': 'not-probed'
};

function renderStrip() {
  const s = $('#strip'), b = STATE.bridge;
  s.classList.remove('on', 'verify', 'warn', 'off');
  $('#stripPort').textContent = '';
  const setPairChip = !!b.paired;
  $('#pairChip').hidden = !setPairChip || capturing;
  $('#unpairedRow').hidden = !(!b.paired && !capturing);
  $('#btnRepair').style.display = b.paired ? 'none' : '';
  let key = 'off';
  if (b.state === 'connected') key = 'connected';
  else if (b.state === 'verifying') key = 'verifying';
  else if (b.state === 'warn') key = 'warn';
  s.classList.add(key);
  $('#stripTxt').textContent = STRIP_TEXTS[key][0] + ' / ' + STRIP_TEXTS[key][1];
  if (b.state === 'connected' && b.port) {
    $('#stripPort').textContent = '— :' + b.port + (b.version ? ' · v' + b.version : '');
  }
  $('#btnStore').hidden = key !== 'warn';
  const r = REASONS[b.reason];
  $('#stripReason').hidden = !(b.reason && b.reason !== 'ok' && REASONS[b.reason]);
  if (!$('#stripReason').hidden) $('#stripReason').textContent = REASONS[b.reason];
  // v2.6 (B1): footer swap — Wake when the bridge is down, Exit when it is really connected
  $('#btnWake').hidden = b.connected;
  $('#btnExitApp').hidden = !b.connected;
}

function setCapturing(on) {
  capturing = on;
  $('#capChip').hidden = !on;
  $('#pairChip').hidden = on || !STATE.bridge.paired;
  $('#unpairedRow').hidden = on || !!STATE.bridge.paired;
}

async function refreshState() {
  const r = await msg({ type: 'a72-hi' });
  STATE = Object.assign({ enabled: true, bridge: { state: 'off', reason: 'not-probed' }, perms: {} }, r);
  STATE.bridge = Object.assign({ state: 'off', reason: 'not-probed', paired: false }, r.bridge);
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
  toast('g', on ? 'تم تفعيل الالتقاط — الحبوبة والقائمة عادتا / Capture enabled.' : 'تم إيقاف الالتقاط — الصفحات لم تُلمس / Capture disabled — pages untouched.');
}
$('#tglMaster').addEventListener('click', flipToggle);
$('#tglMaster').addEventListener('keydown', e => {
  if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); flipToggle(); }
});

/* ------------------------------------------------------------ retry / open / wake / exit-app / options / repair */
$('#btnRetry').addEventListener('click', async () => {
  setCapturing(true);
  const r = await msg({ type: 'a72-reconnect' });
  STATE.bridge = Object.assign({}, STATE.bridge, {
    state: r.state, reason: r.reason, port: r.port, version: r.version,
    paired: STATE.bridge.paired || r.state === 'connected'
  });
  setCapturing(false);
  renderStrip();
  toast(r.state === 'connected' ? 'g' : 'w', r.state === 'connected'
    ? 'متصل · تم التحقق من جسر HMAC — المنفذ ' + r.port + ' (' + ((r.ms / 1000) || 0).toFixed(1) + 'ث)'
    : 'غير متصل · ' + humanReason(r.reason));
});
$('#btnOpenApp').addEventListener('click', async () => {
  const r = await msg({ type: 'a72-open-app' });
  toast('g', r.mode === 'native-host'
    ? 'يفتح AFRAIM72 عبر المضيف الأصلي… / opening via the native host…'
    : 'يفتح AFRAIM72 عبر afraim72://… / opening via the afraim72:// hand-off…');
});
// v2.6 (B1): wake the program hidden in the tray via the afraim72_wake host
$('#btnWake').addEventListener('click', async () => {
  $('#stripTxt').textContent = 'Waking AFRAIM72 (hidden)…';
  const r = await msg({ type: 'a72-wake' });
  if (r && r.ok) { toast('g', r.running ? 'AFRAIM72 is already running — reconnected.' : 'AFRAIM72 started hidden in the tray.'); }
  else { toast('w', 'Could not wake the app — install the connector host (see options).'); }
  await refreshState();
});
// v2.6 (B1): graceful engine exit through the signed /app/exit gate
$('#btnExitApp').addEventListener('click', async () => {
  const r = await msg({ type: 'a72-exit-app' });
  if (r && r.ok) { toast('g', 'AFRAIM72 stopped — the bridge is down.'); }
  else { toast('w', 'Exit failed — ' + humanReason(r && (r.reason || r.reason2))); }
  await refreshState();
});
$('#btnOptions').addEventListener('click', () => chrome.runtime.openOptionsPage());
$('#btnRepair').addEventListener('click', () => showView('wizard'));
function humanReason(r) {
  return ({
    'no-bridge': 'لا جسر على 7272–7290 / no bridge on 7272–7290',
    'pairing-closed': 'نافذة الاقتران مغلقة — الإعدادات ▸ تكامل المتصفح ▸ اقتران متصفح',
    'bad-signature': 'الرمز مرفوض — أعد اقتران المتصفح / token rejected — re-pair',
    'rejected-origin': 'الأصل مرفوض من الجسر / origin rejected',
    'host-permission-needed': 'إذن الجسر المحلي مطلوب — أعد الاقتران',
    'not-probed': 'لم يُفحص بعد / not probed yet'
  }[r]) || (r || 'الجسر غير متصل');
}

$('#btnStore').addEventListener('click', () => {
  // §13-9: store-signed only — open the OFFICIAL store (search page until the listing exists);
  // no self-update channel exists anywhere in this extension.
  chrome.tabs.create({ url: 'https://chromewebstore.google.com/search/AFRAIM72', active: true });
});

/* ------------------------------------------------------------ views (main / wizard 2 / success 3) */
function showView(v) {
  $('#viewMain').hidden = v !== 'main';
  $('#viewWizard').hidden = v !== 'wizard';
  $('#viewSuccess').hidden = v !== 'success';
  if (v === 'wizard') {
    $('#wizState').textContent = '';
    $('#wizState').closest('.wiz').classList.remove('state-busy');
    const first = $('.code'); if (first) first.focus();
  }
}
$('#btnPairCta').addEventListener('click', () => showView('wizard'));
$('#btnPairLater').addEventListener('click', () => showView('main'));

const codeInputs = $$('.code');
codeInputs.forEach((inp, i) => {
  inp.addEventListener('input', () => {
    inp.value = inp.value.replace(/\D/g, '').slice(0, 1);
    if (inp.value && i < codeInputs.length - 1) codeInputs[i + 1].focus();
    const full = codeInputs.every(x => x.value.length === 1);
    $('#btnPairGo').disabled = !full;
    if (full) codeInputs[codeInputs.length - 1].blur();
  });
  inp.addEventListener('keydown', e => {
    if (e.key === 'Backspace' && !inp.value && i > 0) codeInputs[i - 1].focus();
    if (e.key === 'Enter' && !$('#btnPairGo').disabled) $('#btnPairGo').click();
  });
});
$('#btnPairGo').addEventListener('click', async () => {
  const code = codeInputs.map(x => x.value).join('');
  if (code.length !== 6) return;
  $('#btnPairGo').disabled = true;
  $('#wizState').closest('.wiz').classList.add('state-busy');
  $('#wizState').textContent = 'مصافحة HMAC جارية… / HMAC handshake running — no success without a real answer';
  const r = await msg({ type: 'a72-pair-code', code });
  $('#wizState').closest('.wiz').classList.remove('state-busy');
  $('#wizState').textContent = '';
  $('#btnPairGo').disabled = false;
  if (r.ok) {
    const ag = $('#succAgent'); ag.className = 'agline mono num';
    ag.textContent = 'تم التحقق من جسر Chrome خلال ' + ((r.ms / 1000) || 0).toFixed(1) + ' ثانية — الرمز + nonce + الأصل OK';
    showView('success');
    setTimeout(() => { showView('main'); refreshState().then(scanTab); }, 2500);
  } else {
    // §15.6: failure names the exact step — step 0 perm · 3 port · 4 token · 5 handshake
    const stepName = { 0: 'إذن الجسر المحلي', 3: 'المنفذ (لا جسر على 7272..7290)', 4: 'الرمز (مرفوض أو نافذة الاقتران مغلقة)', 5: 'المصافحة (HMAC)' }[r.step] || 'خطوة غير معروفة';
    $('#wizState').textContent = 'فشل عند: ' + stepName + ' · ' + (r.reason || '');
  }
});

/* ------------------------------------------------------------ tab scan (video + links — real page, activeTab only) */
async function scanTab() {
  setCapturing(true);
  const r = await msg({ type: 'a72-scan' }).finally(() => setCapturing(false));
  if (r && r.reason === 'capture-disabled') toast('w', 'Capture is disabled — turn on the master toggle.');  // K1-3
  SCAN = (r && r.ok) ? r : null;
  renderVideoTab();
  renderLinksTab();
}

/* ------------------------------------------------------------ TAB 1 · video + full/part capture (§13-6) */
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
  empty.style.display = 'none'; wrap.style.display = 'flex';
  pickedVideo = vids[0];
  try { $('#vidTitle').textContent = new URL(SCAN.url).hostname; } catch (e) { $('#vidTitle').textContent = SCAN.title || 'فيديو'; }
  const d = fmtDur(pickedVideo.duration);
  $('#vidSub').textContent = (d ? 'المدة ' + d + ' · ' : '') + 'تنسيقات حقيقية من الصفحة / real sources from the page';

  const cards = $('#fmtCards');
  cards.innerHTML = '';
  const srcs = pickedVideo.sources.length ? pickedVideo.sources : [{ url: pickedVideo.url, label: 'المصدر الحالي Current source' }];
  srcs.forEach((s, i) => {
    const f = document.createElement('button');
    f.type = 'button';
    f.className = 'fmt' + (i === 0 ? ' on' : '');
    f.innerHTML = '<div><b></b><span></span></div><span class="ck"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg></span>';
    f.querySelector('b').textContent = s.label.slice(0, 44);
    const m = /\.([a-z0-9]{1,5})(\?|#|$)/i.exec(s.url || '');
    f.querySelector('span').textContent = (m ? m[1].toUpperCase() : 'SOURCE') + ' · رابط مباشر direct';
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
  if (!finite) { setCapMode('full'); $('#capPart').disabled = true; $('#capPart').title = 'لا مدة معلنة من الصفحة — الالتقاط الجزئي معطل'; }
  else { $('#capPart').disabled = false; $('#capPart').title = ''; $('#trimTo').placeholder = fmtDur(pickedVideo.duration); }
  $('#btnVidDl').disabled = $('#btnVidQ').disabled = false;
}

function setCapMode(mode) {
  const full = mode === 'full';
  $('#capFull').classList.toggle('on', full);
  $('#capPart').classList.toggle('on', !full);
  $('#capFull').setAttribute('aria-selected', String(full));
  $('#capPart').setAttribute('aria-selected', String(!full));
  $('#partRow').style.display = full ? 'none' : 'flex';
}
$('#capFull').addEventListener('click', () => setCapMode('full'));
$('#capPart').addEventListener('click', () => setCapMode('part'));
$('#btnSrt').addEventListener('click', () => $('#srtFile').click());
$('#srtFile').addEventListener('change', () => {
  const f = $('#srtFile').files[0];
  $('#srtName').textContent = f ? f.name : '';        // K1-4: the row shows the real chosen name
});

function videoItem(queue) {
  const item = {
    url: pickedSource || (pickedVideo && pickedVideo.url),
    kind: 'video',
    name: null, referer: SCAN ? SCAN.url : undefined
  };
  try { item.name = decodeURIComponent(new URL(item.url).pathname.split('/').pop()) || null; } catch (e) {}
  if ($('#capPart').classList.contains('on')) {
    const from = parseDur($('#trimFrom').value), to = parseDur($('#trimTo').value);
    if (from != null && to != null && to > from) item.part = { from, to };
  }
  // K1-1: «Add to queue» is a real paused add — the flag rides on the item to /add;
  // Download now sends no queue key (immediate, as before).
  if (queue) item.queue = true;
  // K1-2: the sidecar is real content now ({name, content}) — read from the chosen File at
  // send time (readSrt below), not a name-only string.
  return { item, queue };
}
$('#btnVidDl').addEventListener('click', () => sendOne(videoItem(false)));
$('#btnVidQ').addEventListener('click', () => sendOne(videoItem(true)));

const SRT_MAX = 2 * 1024 * 1024;                    // K1-2: engine caps the .srt sidecar at 2 MiB

async function readSrt() {
  // Returns {name, content} or null. CHOSEN BEHAVIOR for an oversized/unreadable file: the send
  // PROCEEDS WITHOUT the srt (least surprising — the user's download click still works; only the
  // sidecar is dropped) with an honest warn toast. Aborting the whole send for a subtitle
  // problem would punish an unrelated action.
  const f = $('#srtFile').files[0];
  if (!f) return null;
  if (f.size > SRT_MAX) { toast('w', 'Subtitle too large (over 2 MiB)'); return null; }
  try {
    const text = await new Promise((res, rej) => {
      const fr = new FileReader();
      fr.onload = () => res(String(fr.result));
      fr.onerror = () => rej(fr.error || new Error('srt-read-failed'));
      fr.readAsText(f);
    });
    return { name: f.name, content: text };
  } catch (e) {
    toast('w', 'Could not read the subtitle file — sending without it.');
    return null;
  }
}

async function sendOne({ item, queue }) {
  const srt = await readSrt();
  if (srt) item.srt = srt;                            // K1-2: real transfer {name, content}
  setCapturing(true);
  const r = await msg({ type: 'a72-send', item }).finally(() => setCapturing(false));
  if (r.ok && r.mode === 'bridge') {
    if (r.paused === true) {
      // K1-1: the engine echoed «paused» — the queue add is REAL, say so from the response
      toast('g', 'Added to the queue (paused)' + (r.position ? ' — position ' + r.position : ''));
    } else {
      const pos = r.position ? ' — الموضع ' + r.position : '';
      toast('g', (queue ? 'أُرسل إلى قائمة الانتظار' + pos + ' Sent to queue' : 'أُرسل إلى AFRAIM72' + pos + ' Sent to AFRAIM72') + ' · ' + (item.name || 'الرابط'));
    }
    if (typeof r.srt === 'string') toast('g', 'Subtitle saved beside the download: ' + r.srt);  // K1-2
  } else if (r.reason === 'capture-disabled') {
    toast('w', 'Capture is disabled — turn on the master toggle.');  // K1-3
  } else if (r.ok && r.mode === 'protocol') {
    toast('w', 'أُرسل إلى قائمة الانتظار — يفتح AFRAIM72 ويلتقطه / Opening AFRAIM72 — the app takes the link.');
  } else {
    toast('w', 'تعذر الإرسال · ' + (r.error || 'رفض الجسر bridge refused'));
  }
}

/* ------------------------------------------------------------ TAB 2 · page links */
const CHIP_KINDS = [
  ['all', 'الكل All'], ['video', 'فيديو Video'], ['file', 'ملفات Files'], ['torrent', 'تورنت Torrents'], ['other', 'أخرى Other']
];
function renderLinksTab() {
  const links = (SCAN && SCAN.links) || [];
  const counts = { all: links.length, video: 0, file: 0, torrent: 0, other: 0 };
  links.forEach(l => counts[l.kind] = (counts[l.kind] || 0) + 1);

  const chips = $('#chips');
  chips.innerHTML = '';
  let any = false;
  CHIP_KINDS.forEach(([k, label]) => {
    if (k !== 'all' && counts[k] === 0) return;              // honest chips only — no zero clutter
    any = true;
    const c = document.createElement('button');
    c.type = 'button';
    c.className = 'countchip' + (chipFilter === k ? ' on' : '');
    c.innerHTML = label + ' <span class="cn num"></span>';
    c.querySelector('.cn').textContent = counts[k];
    c.addEventListener('click', () => { chipFilter = k; renderLinksTab(); });
    chips.appendChild(c);
  });
  $('#linksEmpty').style.display = links.length ? 'none' : 'flex';

  const list = $('#linkList');
  list.innerHTML = '';
  const ft = filterText.toLowerCase();
  const shown = links.filter(l =>
    (chipFilter === 'all' || l.kind === chipFilter) &&
    (!ft || l.name.toLowerCase().includes(ft) || l.url.toLowerCase().includes(ft)));
  shown.forEach(l => {
    const row = document.createElement('div');
    row.className = 'linkrow' + (selected.has(l.url) ? ' sel' : '');
    row.setAttribute('role', 'button'); row.tabIndex = 0;
    row.setAttribute('aria-label', 'تحديد ' + l.name);
    row.innerHTML = '<span class="ext-badge"></span><b></b>' +
      '<button class="cp" title="نسخ الرابط Copy link" aria-label="نسخ الرابط"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="12" height="12" rx="2.5"/><path d="M5 15H4.5A1.5 1.5 0 0 1 3 13.5v-9A1.5 1.5 0 0 1 4.5 3h9A1.5 1.5 0 0 1 15 4.5V5"/></svg></button>';
    row.querySelector('.ext-badge').textContent = l.ext;
    row.querySelector('b').textContent = l.name;
    // sizes stay absent unless the page itself provided one — nothing is invented
    row.title = l.url;
    row.querySelector('.cp').addEventListener('click', async e => {
      e.stopPropagation();
      const btn = e.currentTarget;
      try { await navigator.clipboard.writeText(l.url); } catch (err) { return; }
      btn.classList.add('ok');
      toast('g', 'تم نسخ الرابط — يتحقق منه AFRAIM72 بمجرد لصقه Copied — AFRAIM72 probes it once pasted');
      setTimeout(() => btn.classList.remove('ok'), 1200);
    });
    const flip = () => {
      if (selected.has(l.url)) selected.delete(l.url); else selected.add(l.url);
      row.classList.toggle('sel');
      syncSelRow(shown);
    };
    row.addEventListener('click', flip);
    row.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); flip(); } });
    list.appendChild(row);
  });

  const tgl = $('#tglAll');
  const allSel = shown.length > 0 && shown.every(l => selected.has(l.url));
  tgl.classList.toggle('on', allSel);
  tgl.setAttribute('aria-checked', String(allSel));
  $('#selAllTxt').textContent = 'تحديد الكل (' + shown.length + ') Select all';
  tgl.onclick = () => {
    const on = !allSel;
    shown.forEach(l => on ? selected.add(l.url) : selected.delete(l.url));
    renderLinksTab();
  };
  syncSelRow(shown);
}
function syncSelRow(shown) {
  const n = (shown || []).filter(l => selected.has(l.url)).length;
  $('#btnSendSel').childNodes[0].textContent = 'إرسال المحدد (' + n + ') ';
  $('#btnSendSel').disabled = n === 0;
}
$('#linkFilter').addEventListener('input', e => { filterText = e.target.value; renderLinksTab(); });
$('#btnSendSel').addEventListener('click', async () => {
  const links = (SCAN && SCAN.links) || [];
  const urls = links.map(l => l.url).filter(u => selected.has(u));
  if (!urls.length) return;
  setCapturing(true);
  let okBridge = 0, okProto = 0, fail = 0;
  for (const u of urls) {
    const r = await msg({ type: 'a72-send', item: { url: u, kind: (SCAN.links.find(l => l.url === u) || {}).kind || 'link', referer: SCAN.url } });
    if (r && r.reason === 'capture-disabled') { toast('w', 'Capture is disabled — turn on the master toggle.'); break; }  // K1-3
    if (r.ok && r.mode === 'bridge') okBridge++;
    else if (r.ok) okProto++; else fail++;
  }
  setCapturing(false);
  selected.clear();
  renderLinksTab();
  if (okBridge) toast('g', 'أُرسلت ' + okBridge + ' روابط إلى AFRAIM72 Sent ' + okBridge + ' links');
  if (okProto) toast('w', 'يفتح AFRAIM72 لـ ' + okProto + ' روابط… Opening AFRAIM72 for ' + okProto + ' links…');
  if (fail) toast('w', fail + ' روابط رفضها الجسر refused by the bridge');
});

/* ------------------------------------------------------------ TAB 3 · downloads (LIVE only — honest offline/empty) */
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
      $('#dlOffTitle').textContent = 'الاقتران مغلق';
      $('#dlOffSub').textContent = 'افتح AFRAIM72 ▸ الإعدادات ▸ تكامل المتصفح ▸ اقتران متصفح ثم أعد التحقق — Pairing is closed; open Settings ▸ Browser integration ▸ Pair a browser.';
    } else if (r.reason === 'bad-signature' || r.reason === 'rejected-origin') {
      $('#dlOffTitle').textContent = 'رمز الجسر مرفوض';
      $('#dlOffSub').textContent = 'الجسر يعمل لكنه رفض هذا المتصفح — اضغط إعادة التحقق لإعادة الاقتران / The bridge rejected this browser — press retry to re-pair.';
    } else if (r.reason === 'host-permission-needed') {
      $('#dlOffTitle').textContent = 'إذن الجسر المحلي مطلوب';
      $('#dlOffSub').textContent = 'أعد الاقتران ليطلب المتصفح إذن 127.0.0.1 — re-pair to grant the local-bridge permission.';
    } else {
      $('#dlOffTitle').textContent = 'AFRAIM72 ليس قيد التشغيل';
      $('#dlOffSub').textContent = 'ابدأ التطبيق، يقوم Connector بالاقتران تلقائيًا وتصبح هذه القائمة مباشرة — Start the app; the Connector pairs automatically and this list goes live.';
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
      '<div class="l1"><b></b><span class="pct num"></span><span class="spd num ltr"></span></div>' +
      '<div class="seg8">' + '<i></i>'.repeat(MONO_MAX) + '</div>';
    row.querySelector('b').textContent = it.name || 'تنزيل download';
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
  toast(r.ok ? 'g' : 'w', r.ok ? 'كل التنزيلات متوقفة مؤقتًا All downloads paused' : 'المحرك رفض الإيقاف The engine refused the pause');
  renderQueue();
});
$('#btnResumeAll').addEventListener('click', async () => {
  const r = await msg({ type: 'a72-resume-all' });
  toast(r.ok ? 'g' : 'w', r.ok ? 'كل التنزيلات استؤنفت All downloads resumed' : 'المحرك رفض الاستئناف The engine refused the resume');  // v2.10-R3 (m-2): refusal is a warn, not a green check
  renderQueue();
});

/* ------------------------------------------------------------ boot */
refreshState().then(scanTab);
msg({ type: 'a72-fallback-drain' });
