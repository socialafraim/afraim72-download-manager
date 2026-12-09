/*!
 * AFRAIM72 Connector 2.5 — options logic (§15.7 — REAL build, v2.10 round)
 * Every control is real: storage-backed, permission-gated where §0 requires it,
 * and the port check runs a REAL scan of 7272..7290. No dead controls (kit law).
 */
'use strict';

const $ = s => document.querySelector(s);
const $$ = s => Array.from(document.querySelectorAll(s));
const msg = (payload) => new Promise(res => chrome.runtime.sendMessage(payload, r => res(r || {})));

function toast(tone, text) {
  const w = $('#toastWrap');
  w.innerHTML = '';
  const t = document.createElement('div');
  t.className = 'toast' + (tone === 'w' ? ' w' : '');
  t.innerHTML = '<span class="tick"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg></span><div></div>';
  t.querySelector('div').textContent = text;
  w.appendChild(t);
  setTimeout(() => t.classList.add('out'), 2100);
  setTimeout(() => t.remove(), 2500);
}
function setTgl(el, on) { el.classList.toggle('on', on); el.setAttribute('aria-checked', String(on)); }

/* ------------------------------------------------------------ state */
let CFG = {};

async function loadAll() {
  const { cfg } = await chrome.storage.local.get(['cfg']);
  CFG = Object.assign({ theme: 'system', exts: ['.exe', '.zip', '.mp4', '.iso', '.torrent', 'magnet:'], minSizeMB: 0, sites: [], adopt: false, notifyStart: false }, cfg || {});
  const hi = await msg({ type: 'a72-hi' });
  renderPairing(hi);
  renderPerms(hi);
  renderExts();
  renderSites();
  setTgl($('#tglAdopt'), !!CFG.adopt);
  setTgl($('#tglNotifyStart'), !!CFG.notifyStart);
  $('#minSize').value = String(CFG.minSizeMB || 0);
  $$('#themeSeg button').forEach(b => b.classList.toggle('on', b.dataset.theme === (CFG.theme || 'system')));
  applyTheme(CFG.theme || 'system');
}

const SYS_DARK = window.matchMedia('(prefers-color-scheme: dark)');   // v2.10-R3 (m-3)
function applyTheme(t) {
  // «النظام System» now genuinely follows the OS setting (and live changes), matching the
  // honest-behavior law — before this it silently meant light.
  document.body.classList.toggle('theme-dark', t === 'dark' || (t === 'system' && SYS_DARK.matches));
}
SYS_DARK.addEventListener('change', () => { if ((CFG.theme || 'system') === 'system') applyTheme('system'); });

/* ------------------------------------------------------------ 1) pairing */
function renderPairing(hi) {
  const b = hi.bridge || {};
  if (b.state === 'connected') {
    $('#pairState').textContent = '● متصل — تم التحقق من جسر HMAC Connected · HMAC bridge verified';
    $('#pairState').style.color = 'var(--good)';
    $('#pairMeta').textContent = 'المنفذ ' + b.port + (b.version ? ' · إصدار الجسر v' + b.version : '') + ' — إعادة الاقتران تلقائية من الآن (§13-2)';
    $('#pairReason').textContent = '';
  } else if (b.paired) {
    $('#pairState').textContent = '! مقترن — الجسر لا يجيب Paired — bridge not answering';
    $('#pairState').style.color = 'var(--warn)';
    $('#pairMeta').textContent = 'اضغط «إعادة التحقق» — أو افتح التطبيق أولًا';
  } else {
    $('#pairState').textContent = '— غير مقترن Unpaired';
    $('#pairState').style.color = 'var(--txt2)';
    $('#pairMeta').textContent = 'الاقتران يبدأ من منبثقة الإضافة (زر ↻ أو «اقتران Pair») — أو من التطبيق: مساعدة ▸ «أضف AFRAIM72 إلى متصفحي»';
  }
  const R = {
    'pairing-closed': 'pairing-closed — نافذة الاقتران مغلقة',
    'bad-signature': 'bad-signature — الرمز مرفوض',
    'rejected-origin': 'origin-denied — الأصل مرفوض',
    'no-bridge': 'no-bridge-on-7272..7290',
    'host-permission-needed': 'host-permission-missing — إذن 127.0.0.1 مطلوب'
  };
  $('#pairReason').textContent = b.reason && R[b.reason] ? R[b.reason] : '';
}
$('#btnReconnect').addEventListener('click', async () => {
  const r = await msg({ type: 'a72-reconnect' });
  const hi = await msg({ type: 'a72-hi' });
  renderPairing(hi);
  toast(r.state === 'connected' ? 'g' : 'w',  // v2.10-R3 (m-2): two-arg form — the old one-arg call rendered an empty pill
    r.state === 'connected' ? 'متصل — المنفذ ' + r.port + ' خلال ' + ((r.ms / 1000) || 0).toFixed(1) + 'ث'
        : 'غير متصل · ' + (r.reason || 'لا جسر'));
});
$('#btnCopyA72').addEventListener('click', async () => {
  // §13-1 reserve: a copyable afraim72:// link the user can hand to the app manually
  try { await navigator.clipboard.writeText('afraim72://open'); toast('g', 'تم نسخ afraim72://open — الصقه في شريط العنوان'); }  // v2.10-R3 (m-2)
  catch (e) { toast('w', 'تعذر النسخ — المتصفح رفض الوصول للحافظة'); }
});
$('#btnUnpair').addEventListener('click', async () => {
  await msg({ type: 'a72-unpair' });
  const hi = await msg({ type: 'a72-hi' });
  renderPairing(hi);
  toast('g', 'أُزيل الاقتران — الزر ↻ في المنبثقة يبدأ معالجًا جديدًا');  // v2.10-R3 (m-2)
});

/* ------------------------------------------------------------ 2) capture rules */
function renderExts() {
  const w = $('#extList');
  w.innerHTML = '';
  (CFG.exts || []).forEach(x => {
    const c = document.createElement('span');
    c.className = 'extchip';
    c.innerHTML = '<span></span><button title="إزالة Remove" aria-label="إزالة ' + x + '">×</button>';
    c.querySelector('span').textContent = x;
    c.querySelector('button').addEventListener('click', async () => {
      CFG.exts = CFG.exts.filter(v => v !== x);
      await msg({ type: 'a72-set', patch: { exts: CFG.exts } });
      renderExts();
    });
    w.appendChild(c);
  });
}
$('#btnExtAdd').addEventListener('click', async () => {
  let v = $('#extInput').value.trim().toLowerCase();
  if (!v) return;
  if (!v.startsWith('.') && v !== 'magnet:') v = '.' + v;
  if (CFG.exts.includes(v)) { toast('w', 'الامتداد موجود بالفعل'); return; }
  CFG.exts.push(v);
  await msg({ type: 'a72-set', patch: { exts: CFG.exts } });
  $('#extInput').value = '';
  renderExts();
});

function renderSites() {
  const w = $('#siteRows');
  w.innerHTML = '';
  (CFG.sites || []).forEach(s => {
    const r = document.createElement('div');
    r.className = 'siterow';
    r.innerHTML = '<span class="dom"></span><span class="tgl sm2"></span><button class="rm" title="إزالة Remove">×</button>';
    r.querySelector('.dom').textContent = s.domain;
    const tg = r.querySelector('.tgl');
    setTgl(tg, !!s.deep);
    tg.addEventListener('click', async () => {
      s.deep = !s.deep;
      setTgl(tg, s.deep);
      await msg({ type: 'a72-set', patch: { sites: CFG.sites } });
    });
    r.querySelector('.rm').addEventListener('click', async () => {
      CFG.sites = CFG.sites.filter(v => v !== s);
      await msg({ type: 'a72-set', patch: { sites: CFG.sites } });
      renderSites();
    });
    w.appendChild(r);
  });
}
$('#btnSiteAdd').addEventListener('click', async () => {
  let v = $('#siteInput').value.trim().toLowerCase().replace(/^https?:\/\//, '').replace(/\/.*$/, '');
  if (!v) return;
  if (CFG.sites.some(s => s.domain === v)) { toast('w', 'الموقع مسجل بالفعل'); return; }
  CFG.sites.push({ domain: v, deep: true });
  await msg({ type: 'a72-set', patch: { sites: CFG.sites } });
  $('#siteInput').value = '';
  renderSites();
});

/* permission-gated toggles (§0: optional, requested on the user's own toggle) */
function renderPerms(hi) {
  // honest sync: a toggle stored ON whose permission is NOT granted flips back OFF visually —
  // the UI never claims an allowed behavior the browser has not granted
  const P = hi.perms || {};
  if (CFG.adopt && !P.downloads) { CFG.adopt = false; setTgl($('#tglAdopt'), false); }
  if (CFG.notifyStart && !P.notifications) {
    CFG.notifyStart = false;
    setTgl($('#tglNotifyStart'), false);
  }
}
async function permGate(tglEl, key, perm, label) {
  setTgl(tglEl, !!CFG[key]);
  tglEl.addEventListener('click', async () => {
    const on = !CFG[key];
    if (on) {
      const hi = await msg({ type: 'a72-hi' });
      const have = hi.perms && hi.perms[perm];
      if (!have) {
        const r = await msg({ type: 'a72-perm-request', perm });
        if (!r || !r.ok) { toast('w', 'لم يُمنح إذن ' + label + ' — بقيت الميزة مطفأة بصدق'); return; }
      }
    } else {
      await msg({ type: 'a72-perm-drop', perm });
    }
    CFG[key] = on;
    setTgl(tglEl, on);
    await msg({ type: 'a72-set', patch: { [key]: on } });
    toast(on ? 'g' : 'w', on ? 'مُفعّل — إذن ' + label + ' ممنوح' : 'مُعطّل — وأُزيل إذن ' + label);  // v2.10-R3 (m-2)
  });
  tglEl.addEventListener('keydown', e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); tglEl.click(); } });
}
permGate($('#tglAdopt'), 'adopt', 'downloads', 'downloads');
permGate($('#tglNotifyStart'), 'notifyStart', 'notifications', 'الإشعارات');

/* private windows — honest browser answer only (§13-4) */
chrome.extension.isAllowedIncognitoAccess(aloud => {
  $('#incogState').textContent = aloud ? 'مسموح في الخاصة ✓' : 'غير مسموح في الخاصة';
  $('#incogState').className = 'chipstat ' + (aloud ? 'ok' : 'no');
});

$('#btnMinSize').addEventListener('click', async () => {
  const v = Math.max(0, parseInt($('#minSize').value, 10) || 0);
  CFG.minSizeMB = v;
  await msg({ type: 'a72-set', patch: { minSizeMB: v } });
  toast('g', 'حُفظ الحد الأدنى: ' + v + ' ميجابايت — يُطبَّق مع محرك الالتقاط العميق (§13-7)');  // v2.10-R3 (m-2)
});

/* ------------------------------------------------------------ 3) appearance */
$$('#themeSeg button').forEach(b => b.addEventListener('click', async () => {
  $$('#themeSeg button').forEach(x => x.classList.remove('on'));
  b.classList.add('on');
  CFG.theme = b.dataset.theme;
  applyTheme(CFG.theme);
  await msg({ type: 'a72-set', patch: { theme: CFG.theme } });
}));

/* ------------------------------------------------------------ 5) advanced — real port scan */
$('#btnPortCheck').addEventListener('click', async () => {
  $('#portNote').textContent = 'جارٍ فحص 7272..7290… scanning';
  const t0 = Date.now();
  const r = await msg({ type: 'a72-reconnect' });
  const ms = Date.now() - t0;
  if (r.state === 'connected') {
    $('#portVal').textContent = ':' + r.port;
    $('#portNote').textContent = 'bridge answered on 127.0.0.1:' + r.port + ' in ' + (ms / 1000).toFixed(2) + 's — v' + (r.version || '?');
  } else {
    $('#portVal').textContent = '—';
    $('#portNote').textContent = 'no answer on 127.0.0.1:7272..7290 (' + (ms / 1000).toFixed(2) + 's) — ' + (r.reason || 'offline') + ' — المنفذ يملكه التطبيق؛ الإضافة تمسح فقط';
  }
  const hi = await msg({ type: 'a72-hi' });
  renderPairing(hi);
});

loadAll();
