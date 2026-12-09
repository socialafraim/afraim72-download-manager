/*!
 * AFRAIM72 Connector 2.5 — background service worker (Chrome MV3, build of §15 — v2.10 round)
 *
 * REAL build of 12-EXTENSION-MV3 (owner word «اعملهم», 2026-12-01). Spec: 6-EXTENSIONS-GUIDE §15.
 * Behavior re-licensed from the declared v1 reference (7-EXTENSIONS-PACKAGE — read-only) onto the
 * §0 least-privilege model:
 *   - FIXED permissions: activeTab + storage + contextMenus + nativeMessaging + tabs (+ `scripting`
 *     = amendment A-1: it is the API gate for activeTab injection and grants no page access by
 *     itself — the full map is in 12-EXTENSION-MV3/README-V2.md).
 *   - OPTIONAL (zero by default, requested on the user's own toggle/action): downloads,
 *     notifications, host http://127.0.0.1/* + http://localhost/* (amendment A-2).
 *   - NO alarms, NO <all_urls> content script — ever (§0/F-044/AP-3). v2.6 audit: `tabs` added
 *     as a FIXED permission — the per-site rules (§15.7-2) need a real tab.url to match domains.
 * Owner laws honored here: real verification only (never fake connected — §15.12-15), honest
 * fallback chain host → afraim72:// → browser (§13-1), context menu = ONE top-level item (§5)
 * PLUS the owner-approved sub-menu of §15.5 («اعملهم» 2026-12-01 supersedes the
 * «sub-menu needs owner word» clause of §15.12-17).
 * Wire contract: 7-EXTENSIONS-PACKAGE/BRIDGE-API.md (reference) + the V2 amendments listed in
 * README-V2.md §5 (/pair?code=, /add.srt — additive, backward-compatible).
 */
'use strict';

/* ---------------------------------------------------------------- config */
const PROTO = 1;
const PORT_DEFAULT = 7272;
const PORT_MIN = 7272, PORT_MAX = 7290;   // documented fallback range (BRIDGE-API §1)
const REQ_TIMEOUT = 1200;                 // ms — bridge is local, must answer fast
const HOST_ORIGINS = ['http://127.0.0.1/*', 'http://localhost/*'];
const NATIVE_HOST = 'afraim72_wake';      // §13-1 primary launcher — wake host: {"cmd":"wake"} → attach/launch hidden in tray

/* ---------------------------------------------------------------- storage helpers */
function stGet(keys) {
  return new Promise(res => chrome.storage.local.get(keys, v => res(v || {})));
}
function stSet(obj) {
  return new Promise(res => chrome.storage.local.set(obj, () => res()));
}

/* ---------------------------------------------------------------- small utils */
function nonceHex(n = 16) {
  const b = new Uint8Array(n);
  crypto.getRandomValues(b);
  return Array.from(b).map(x => x.toString(16).padStart(2, '0')).join('');
}
function b2hex(buf) {
  return Array.from(new Uint8Array(buf)).map(x => x.toString(16).padStart(2, '0')).join('');
}
function strBytes(s) { return new TextEncoder().encode(s); }

async function hmacHex(token, message) {
  const key = await crypto.subtle.importKey('raw', strBytes(token),
    { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const sig = await crypto.subtle.sign('HMAC', key, strBytes(message));
  return b2hex(sig);
}

function fetchWithTimeout(url, opts = {}, timeout = REQ_TIMEOUT) {
  const ctl = new AbortController();
  const t = setTimeout(() => ctl.abort(), timeout);
  return fetch(url, { ...opts, signal: ctl.signal }).finally(() => clearTimeout(t));
}

function kindFromUrl(url) {
  const u = (url || '').toLowerCase();
  if (u.startsWith('magnet:')) return 'magnet';
  if (/\.torrent(\?|#|$)/.test(u)) return 'torrent';
  if (/\.(mp4|mkv|webm|avi|mov|m4v|flv|ts|m3u8|mpd|mp3|m4a|flac|wav|ogg|opus)(\?|#|$)/.test(u)) return 'video';
  return 'link';
}

/* ---------------------------------------------------------------- host permission (§15.10: optional only) */
async function hasHostPermission() {
  try { return await chrome.permissions.contains({ origins: HOST_ORIGINS }); }
  catch (e) { return false; }
}

/** Request the local bridge host permission. MUST be called inside a user gesture. */
async function requestHostPermission() {
  try { return await chrome.permissions.request({ origins: HOST_ORIGINS }); }
  catch (e) { return false; }
}

/* ---------------------------------------------------------------- bridge client (wire = BRIDGE-API reference) */
/* v2.6 (B1): after a successful /app/exit ONE automatic reconnect cycle is skipped
 * (suppressedAfterExit — see Bridge.exitApp + the boot poll at the bottom) so the
 * connector never silently re-attaches behind a user who just stopped the program. */
let suppressedAfterExit = false;

const Bridge = {
  port: null, token: null, version: null,
  state: 'off',                     // off | verifying | connected | warn
  reason: 'not-probed',             // machine reason — surfaces verbatim in the strip (§15.2)

  async load() {
    const v = await stGet(['bridge']);
    const b = v.bridge || {};
    this.port = b.port || null;
    this.token = b.token || null;
    this.version = b.version || null;
    this.state = 'off';
  },

  async save() {
    await stSet({ bridge: { port: this.port, token: this.token, version: this.version, at: Date.now() } });
  },

  headers(method, path) {
    const time = String(Math.floor(Date.now() / 1000));
    const nonce = nonceHex();
    return hmacHex(this.token, `${method}\n${path}\n${time}\n${nonce}`).then(sign => ({
      'X-A72-Time': time,
      'X-A72-Nonce': nonce,
      'X-A72-Sign': sign,
      'X-A72-Origin': (typeof chrome !== 'undefined' && chrome.runtime && chrome.runtime.id)
        ? chrome.runtime.id : 'connector'
    }));
  },

  /** Signed request. Returns {ok, status, data}. Never fakes success (§K4/§15.12-15). */
  async signed(method, path, body) {
    if (!this.token || !this.port) return { ok: false, status: 0, data: null, error: 'NO_TOKEN' };
    const h = await this.headers(method, path);
    let res, data = null;
    try {
      res = await fetchWithTimeout(`http://127.0.0.1:${this.port}${path}`, {
        method,
        headers: { 'Content-Type': 'application/json', ...h },
        body: body ? JSON.stringify(body) : undefined
      });
      data = await res.json().catch(() => null);
    } catch (e) {
      this.state = 'off'; this.reason = 'unreachable';
      return { ok: false, status: 0, data: null, error: 'UNREACHABLE' };
    }
    if (res.status === 401 || res.status === 403) {
      this.state = 'warn';
      this.reason = res.status === 401 ? 'bad-signature' : 'rejected-origin';
      return { ok: false, status: res.status, data, error: this.reason };
    }
    if (!res.ok) return { ok: false, status: res.status, data, error: 'HTTP_' + res.status };
    this.state = 'connected'; this.reason = 'ok';
    if (data && data.version) this.version = data.version;
    return { ok: true, status: res.status, data };
  },

  /** Unsigned bootstrap: ask the running app for the bridge token. V2: optional ?code= (wizard §15.6). */
  async pair(port, code) {
    try {
      const q = code ? ('?code=' + encodeURIComponent(code)) : '';
      const res = await fetchWithTimeout(`http://127.0.0.1:${port}/pair${q}`, { method: 'GET' });
      if (!res.ok) {
        let err = null;
        if (res.status === 403) { try { err = (await res.json()).error || 'pairing-closed'; } catch (e) { err = 'pairing-closed'; } }
        return { ok: false, status: res.status, error: err };
      }
      const data = await res.json().catch(() => null);
      if (!data || !data.token || data.proto !== PROTO) return { ok: false, status: res.status, error: 'bad-payload' };
      return { ok: true, token: data.token, version: data.version || null };
    } catch (e) { return { ok: false, status: 0, error: 'unreachable' }; }
  },

  /** Presence probe on one port (unsigned): a real bridge answers 401/403 to unsigned /ping. */
  async probePort(port) {
    try {
      const res = await fetchWithTimeout(`http://127.0.0.1:${port}/ping`, { method: 'GET' }, 700);
      return res.status === 401 || res.status === 403 ? 'alive' : (res.ok ? 'open' : 'no');
    } catch (e) { return 'no'; }
  },

  /** Verify the cached port, else discover 7272 first, then 7273..7290 (real answers only). */
  async connect(force) {
    if (!(await hasHostPermission())) {
      this.state = 'off'; this.reason = 'host-permission-needed';
      await this.save();
      return false;
    }
    if (force) { this.state = 'verifying'; }
    if (this.port && !force) {
      const r = await this.signed('GET', '/ping');
      if (r.ok) { await this.save(); return true; }
    }
    this.state = 'verifying';
    let ports = [];
    if (this.port) ports.push(this.port);
    ports.push(PORT_DEFAULT);
    for (let p = PORT_MIN + 1; p <= PORT_MAX; p++) if (p !== this.port) ports.push(p);

    let sawBridge = false;
    for (const p of ports) {
      const alive = await this.probePort(p);
      if (alive === 'no') continue;
      sawBridge = true;
      this.port = p;
      let r = await this.signed('GET', '/ping');
      if (!r.ok && (r.error === 'NO_TOKEN' || r.status === 401 || r.status === 403)) {
        const pr = await this.pair(p);
        if (pr.ok) { this.token = pr.token; this.version = pr.version; r = await this.signed('GET', '/ping'); }
        else this.reason = pr.error === 'pairing-closed' ? 'pairing-closed' : 'pair-failed';
      }
      if (r.ok) { this.state = 'connected'; this.reason = 'ok'; await this.save(); return true; }
    }
    if (!sawBridge) { this.port = null; this.reason = 'no-bridge'; }
    if (this.reason !== 'ok' && this.reason !== 'pairing-closed' && this.reason !== 'bad-signature'
        && this.reason !== 'rejected-origin') this.reason = this.reason || 'no-bridge';
    this.state = this.reason === 'ok' ? 'connected' : (sawBridge ? 'warn' : 'off');
    await this.save();
    return this.state === 'connected';
  },

  async ensure() {
    if (this.state === 'connected' && this.token && this.port) return true;
    return this.connect(false);
  },

  /* ---------- high-level calls ---------- */
  async queue() {
    const r = await this.signed('GET', '/queue');
    if (!r.ok) return r;
    const items = Array.isArray(r.data && r.data.items) ? r.data.items : [];
    return { ok: true, items };
  },
  async add(item) {
    const body = {
      url: item.url,
      kind: item.kind || kindFromUrl(item.url),
      name: item.name || undefined,
      referer: item.referer || undefined,
      part: item.part || undefined,
      queue: item.queue === true ? true : undefined,  // K1-1: paused add — engine echoes «paused":true
      srt: item.srt || undefined,                     // K1-2: real sidecar {name, content} (README-V2 §5)
      ext: 'connector-2.5.0'
    };
    return this.signed('POST', '/add', body);
  },
  async pauseAll() { return this.signed('POST', '/pause-all', {}); },
  async resumeAll() { return this.signed('POST', '/resume-all', {}); },

  /** Graceful program exit (engine POST /app/exit — same HMAC gate as /pause-all, body may be empty). */
  async exitApp() {
    const r = await this.signed('POST', '/app/exit');
    if (r && r.ok) {
      this.state = 'off'; this.reason = 'stopped-by-user';
      suppressedAfterExit = true;             // skip ONE automatic reconnect cycle (boot poll below)
    }
    return r;
  },

  async adopt(payload) { return this.signed('POST', '/adopt', payload); }
};

/* ---------------------------------------------------------------- badge — the six §15.4 states, real inputs only */
async function computeBadge() {
  const { cfg, bridge } = await stGet(['cfg', 'bridge']);
  const enabled = !cfg || cfg.enabled !== false;
  const b = bridge || {};
  // returns {text, color, title-AR, title-EN}
  if (!enabled) {
    return { text: '', color: '#97A1B8',
      ar: 'الالتقاط متوقف', en: 'Capture is off' };
  }
  if (b.state === 'connected') {
    const q = await Bridge.queue().catch(() => ({ ok: false }));
    if (q.ok) {
      const act = q.items.filter(i => (i.state || 'active') === 'active').length;
      const pau = q.items.filter(i => i.state === 'paused').length;
      if (q.items.length > 0 && act === 0 && pau > 0) {
        return { text: '❚❚', color: '#D9820B', ar: 'كل التنزيلات متوقفة مؤقتًا', en: 'All downloads paused' };
      }
      if (act > 0) {
        return { text: act > 99 ? '99+' : String(act), color: '#1B70DB',
          ar: 'جارٍ الالتقاط — ' + act + ' تنزيلات نشطة', en: 'Capturing — ' + act + ' active downloads' };
      }
    }
    return { text: '', color: '#1B70DB', ar: 'كونكتور AFRAIM72 — متصل', en: 'AFRAIM72 Connector — connected' };
  }
  if (b.state === 'warn') {
    return { text: '!', color: '#D64545', ar: 'الجسر غير متاح — انقر للإصلاح', en: 'Bridge unavailable — click to repair' };
  }
  if (b.token) { // paired but the bridge is not answering right now
    return { text: '!', color: '#D64545', ar: 'الجسر غير متاح — انقر للإصلاح', en: 'Bridge unavailable — click to repair' };
  }
  return { text: '', color: '#97A1B8', ar: 'كونكتور AFRAIM72 — غير مقترن', en: 'AFRAIM72 Connector — unpaired' };
}

async function refreshBadge() {
  if (!chrome.action) return;
  try {
    const s = await computeBadge();
    await chrome.action.setBadgeBackgroundColor({ color: s.color });
    await chrome.action.setBadgeText({ text: s.text });
    if (chrome.action.setTitle) {
      await chrome.action.setTitle({ title: 'AFRAIM72 Connector — ' + s.ar + ' / ' + s.en });
    }
  } catch (e) { /* badge is best-effort; never lies elsewhere */ }
}

/* ---------------------------------------------------------------- context menus — §5 law + the owner-approved §15.5 sub-menu */
function ensureMenu() {
  if (!chrome.contextMenus) return;
  chrome.storage.local.get(['cfg'], ({ cfg }) => {
    const enabled = !cfg || cfg.enabled !== false;
    chrome.contextMenus.removeAll(() => {
      // §5 — the ONE top-level item (unchanged law)
      chrome.contextMenus.create({
        id: 'a72-dl',
        title: 'تنزيل باستخدام AFRAIM72 / Download with AFRAIM72',
        contexts: ['link', 'page', 'video', 'audio', 'frame'],
        enabled
      });
      // §15.5 — owner-approved sub-menu («اعملهم», 2026-12-01) — page context ONLY
      chrome.contextMenus.create({
        id: 'a72-sub',
        title: 'AFRAIM72',
        contexts: ['page'],
        enabled
      });
      chrome.contextMenus.create({
        id: 'a72-dl-all', parentId: 'a72-sub',
        title: 'تنزيل جميع الروابط في الصفحة / Download all page links',
        contexts: ['page'], enabled
      });
      chrome.contextMenus.create({
        id: 'a72-cap', parentId: 'a72-sub',
        title: 'التقاط هذا الرابط / Capture this link',
        contexts: ['page'], enabled
      });
      chrome.contextMenus.create({
        id: 'a72-copy', parentId: 'a72-sub',
        title: 'نسخ رابط afraim72:// / Copy afraim72:// link',
        contexts: ['page'], enabled
      });
      chrome.contextMenus.create({ id: 'a72-sep', parentId: 'a72-sub', type: 'separator', contexts: ['page'] });
      chrome.contextMenus.create({
        id: 'a72-open', parentId: 'a72-sub',
        title: 'فتح AFRAIM72 / Open AFRAIM72',
        contexts: ['page'], enabled
      });
    });
  });
}

/* ---------------------------------------------------------------- afraim72:// protocol + launch chain (§13-1) */
function protocolUrl(item) {
  const q = new URLSearchParams();
  q.set('url', item.url);
  if (item.name) q.set('name', item.name);
  if (item.referer) q.set('referer', item.referer);
  if (item.kind) q.set('kind', item.kind);
  if (item.part) { q.set('from', String(item.part.from)); q.set('to', String(item.part.to)); }
  // K1-2: the bridge carries the real sidecar ({name, content}); the afraim72:// URL cannot hold
  // file content — object srt is skipped here (protocol hand-off proceeds without the subtitle).
  if (typeof item.srt === 'string') q.set('srt', String(item.srt));
  return 'afraim72://download?' + q.toString();
}

/** Primary launcher: the afraim72_wake native host (§13-1). Falls back to the afraim72:// hand-off tab.
 *  v2.6 (B1) wake contract — send {"cmd":"wake"}; the host launch/attach-es the program HIDDEN
 *  in the tray and replies {"ok":true,"running":bool,"port":u16,"started":bool}. On reply.ok the
 *  bridge is re-verified for real (Bridge.connect(true)); on chrome.runtime.lastError, a refused
 *  reply or no reply within 4s the §13-1 protocol fallback runs instead.
 *  v2.10-R3 (M-1) still holds: connectNative() does NOT throw for an unregistered host — it opens
 *  and then fires onDisconnect with chrome.runtime.lastError, the real failure signal. */
async function launchApp() {
  let port;
  try {
    port = chrome.runtime.connectNative(NATIVE_HOST);
  } catch (e) {
    // synchronous refusal (invalid extension context) → the documented protocol fallback
    handOffTab('afraim72://wake', 4000);
    await Bridge.connect(true);
    return { ok: Bridge.state === 'connected', mode: 'protocol', reason: 'connectNative-refused' };
  }
  return new Promise(resolve => {
    let settled = false;
    // §13-1 fallback: hand-off tab (closes itself ~4s) + one real bridge re-verify afterwards
    const protocolFallback = why => {
      if (settled) return;
      settled = true;
      handOffTab('afraim72://wake', 4000);
      Bridge.connect(true).then(() =>
        resolve({ ok: Bridge.state === 'connected', mode: 'protocol', reason: why }));
    };
    port.onMessage.addListener(reply => {
      if (settled) return;
      if (reply && reply.ok) {
        settled = true;
        // the host woke/attached the program hidden — verify the bridge for real (§15.12-15)
        Bridge.connect(true).then(() => resolve({
          ok: true, mode: 'native-host',
          running: reply.running || false, started: reply.started || false, port: reply.port || null
        }));
      } else {
        protocolFallback('wake-host-refused');
      }
    });
    port.onDisconnect.addListener(() => {
      if (settled) return;
      const err = chrome.runtime.lastError;   // the REAL failure signal (was dead code before)
      // host not registered / failed to start → §13-1 fallback; a clean exit without a reply
      // answers nothing — the no-reply timer below settles it honestly.
      if (err) protocolFallback('native-host: ' + (err.message || 'disconnect'));
    });
    try {
      port.postMessage({ cmd: 'wake' });
    } catch (e) {
      protocolFallback('postMessage-refused');
      return;
    }
    // honesty grace: no reply within 4s → the host never confirmed the wake → §13-1 fallback.
    // No timer «success» — the popup still shows the bridge state, not a fabricated «app opened».
    setTimeout(() => protocolFallback('wake-no-reply'), 4000);
  });
}

function handOffTab(url, ttlMs = 4000) {
  try {
    chrome.tabs.create({ url, active: false }, tab => {
      if (!tab) return;
      // MV3 note: alarms were dropped by the §0 model — a short SW-lifetime timer does the
      // §13-1 self-close. If the SW dies first the tab simply stays; nothing is lost.
      setTimeout(() => {
        try { chrome.tabs.remove(tab.id); } catch (e) {}
      }, ttlMs);
    });
  } catch (e) { /* creation refused (e.g. protocol blocked) — honest failure upstream */ }
}

/* ---------------------------------------------------------------- capture send — bridge → protocol → browser (§13-1) */
const pendingFallback = [];   // re-checked on the next event (popup open / menu / startup)

async function browserContinue(item) {
  // §13-1 last resort: the browser finishes the download itself — needs the OPTIONAL
  // downloads permission; without it nothing is lost (the hand-off tab already ran).
  try {
    const granted = await chrome.permissions.contains({ permissions: ['downloads'] });
    if (!granted || !/^https?:/i.test(item.url || '')) return false;
    await chrome.downloads.download({ url: item.url, saveAs: false });
    return true;
  } catch (e) { return false; }
}

async function sendCapture(item) {
  // K1-3: master-toggle gate — same cfg the menus/badge read; when off, NOTHING touches the
  // bridge (no ensure, no add, no protocol hand-off) and the caller gets a machine reason.
  const { cfg } = await stGet(['cfg']);
  if (cfg && cfg.enabled === false) return { ok: false, reason: 'capture-disabled' };
  const up = await Bridge.ensure();
  if (up) {
    const r = await Bridge.add(item);
    if (r.ok) {
      refreshBadge();
      return {
        ok: true, mode: 'bridge', position: r.data && r.data.position,
        paused: !!(r.data && r.data.paused),                                   // K1-1: queue add echo
        srt: (r.data && typeof r.data.srt === 'string') ? r.data.srt : undefined  // K1-2: sidecar filename
      };
    }
    if (r.status !== 401 && r.status !== 403) {
      return { ok: false, mode: 'bridge', error: (r.data && r.data.error) || ('HTTP_' + r.status) };
    }
  }
  // app closed / token rejected → protocol hand-off (auto-launch through the OS handler)
  handOffTab(protocolUrl(item));
  const canBrowser = /^https?:/i.test(item.url || '');
  if (canBrowser) pendingFallback.push({ item, at: Date.now() });
  return {
    ok: true, mode: 'protocol',
    note: canBrowser ? 'browser-continues-if-app-missing' : 'needs-app',
    reason: Bridge.reason
  };
}

/* ---------------------------------------------------------------- page-links collector (activeTab + scripting only) */
/* v2.10-R3 (M-3): the per-site «deep capture» toggle of options §15.7-2 is now REAL —
 * collectTab() resolves the listed site's deep flag and COLLECT_FN(deepOk) skips shadowRoot
 * recursion when a managed site has deep=false. Sites not listed keep the default deep=true. */
const COLLECT_FN = (deepOk) => {
  const EXT = /\.(exe|zip|rar|7z|mp4|mkv|webm|avi|mov|m4v|ts|iso|torrent|pdf|docx?|xlsx?|pptx?|mp3|m4a|flac|wav|ogg|opus|apk|dmg|gz|tar)(\?|#|$)/i;
  const VIDEO = /\.(mp4|mkv|webm|avi|mov|m4v|flv|ts|m3u8|mpd)(\?|#|$)/i;
  const seen = new Set(), videos = [], links = [];
  const abs = u => { try { return new URL(u, location.href).href; } catch (e) { return null; } };
  const kindOf = u => {
    const s = (u || '').toLowerCase();
    if (s.startsWith('magnet:')) return 'torrent';
    if (/\.torrent(\?|#|$)/.test(s)) return 'torrent';
    if (VIDEO.test(s)) return 'video';
    if (EXT.test(s)) return 'file';
    return 'other';
  };
  const walk = root => {
    const els = root.querySelectorAll('video, source, a[href], button[data-href], [role=link][href]');
    els.forEach(el => {
      if (deepOk !== false && el.shadowRoot) walk(el.shadowRoot);
      const tag = el.tagName.toLowerCase();
      let url = null, label = '';
      if (tag === 'video') { url = el.currentSrc || el.src || null; label = 'video element'; }
      else if (tag === 'source') { url = el.src || null; label = (el.parentElement && el.parentElement.tagName.toLowerCase() === 'video' ? 'video source' : 'source'); }
      else { url = el.getAttribute('href') || el.getAttribute('data-href'); label = (el.textContent || '').trim().slice(0, 80) || 'link'; }
      if (!url) return;
      const u = abs(url);
      if (!u || seen.has(u)) return;
      if (!/^https?:|^magnet:/i.test(u)) return;
      seen.add(u);
      const kind = kindOf(u);
      const name = (() => { try { return decodeURIComponent(new URL(u).pathname.split('/').pop()) || label; } catch (e) { return label; } })();
      if (tag === 'video' || tag === 'source' || kind === 'video') {
        videos.push({ url: u, label: name.slice(0, 60), sources: [{ url: u, label: name.slice(0, 44) || 'Current source' }], duration: NaN });
      } else {
        const m = /\.([a-z0-9]{1,5})(\?|#|$)/i.exec(u);
        links.push({ url: u, name: name.slice(0, 60), kind, ext: (m ? m[1].toUpperCase() : (kind === 'torrent' ? 'MAGNET' : 'URL')) });
      }
    });
  };
  walk(document);
  return { ok: true, url: location.href, title: document.title, videos, links };
};

async function collectTab(tabId) {
  try {
    // v2.10-R3 (M-3): per-site deep flag (options §15.7-2) — listed site with deep=false
    // keeps the page scan to the light DOM only. Unlisted sites stay deep=true (default).
    let deep = true;
    try {
      const tab = await new Promise(res => chrome.tabs.get(tabId, t => res(t)));
      const host = (() => { try { return new URL(tab.url || '').hostname.replace(/^www\./, ''); } catch (e) { return null; } })();
      if (host) {
        const { cfg } = await stGet(['cfg']);
        const hit = ((cfg && cfg.sites) || []).find(s => host === String(s.domain || '').replace(/^www\./, ''));
        if (hit) deep = !!hit.deep;
      }
    } catch (e) { /* keep default deep */ }
    const [r] = await chrome.scripting.executeScript({ target: { tabId }, func: COLLECT_FN, args: [deep] });
    return (r && r.result && r.result.ok) ? r.result : null;
  } catch (e) { return null; }
}

/** «تنزيل جميع الروابط في الصفحة» (§13-7) — real scan, real sends, honest result count. */
async function sendAllPageLinks(pageUrl) {
  const scan = await collectTab(await activeTabId());
  if (!scan) return { ok: false, error: 'scan-denied-or-empty' };
  const { cfg } = await stGet(['cfg']);
  const minSize = (cfg && cfg.minSizeMB) || 0;   // MiB — batch skips KNOWN-size candidates below it (§13-7)
  // v2.10-R3 (M-3): «امتدادات الالتقاط» is now REAL — the stored list governs what the
  // send-all batch picks. Manual per-link clicks stay always available (user intent).
  // Empty list → the legacy non-«other» behavior.
  const exts = ((cfg && cfg.exts) || []).map(x => String(x).toLowerCase());
  const extOf = l => { const m = /\.([a-z0-9]{1,5})(\?|#|$)/i.exec(l.url); return m ? '.' + m[1].toLowerCase() : null; };
  const items = scan.links.filter(l => {
    if (exts.length === 0) return l.kind !== 'other' || EXT_CFG_DEFAULT(l);
    const magnet = l.kind === 'torrent' || /^magnet:/i.test(l.url);
    if (magnet) return exts.includes('magnet:') || exts.includes('.torrent');
    const e = extOf(l);
    return !!e && exts.includes(e);
  });
  // v2.10-R3 (peer E-2): with a non-empty capture-extensions list, ZERO matches stays zero —
  // the user's filter is never silently bypassed (the legacy all-links fallback applies only
  // to the empty-list/legacy mode).
  const sendAll = (exts.length === 0 && items.length === 0) ? scan.links : items;
  // cfg.minSizeMB (§13-7, honest version): skip batch candidates whose size is KNOWN and below
  // the limit. The COLLECT_FN scan payload carries no byte counts today (video/link rows hold
  // url/label/kind/ext only), so nothing is filtered yet — this check is wired for future scan
  // payloads that report sizes (l.bytes / l.sizeBytes, in bytes). Unknown size → never skipped.
  const minBytes = minSize > 0 ? minSize * 1024 * 1024 : 0;
  const send = minBytes > 0 ? sendAll.filter(l => {
    const raw = (l.bytes !== undefined) ? l.bytes : l.sizeBytes;
    const b = Number(raw);
    return !(Number.isFinite(b) && b > 0 && b < minBytes);
  }) : sendAll;
  let okBridge = 0, okProto = 0, fail = 0;
  for (const l of send.slice(0, 50)) {
    const r = await sendCapture({ url: l.url, kind: l.kind, name: l.name, referer: scan.url });
    if (r.ok && r.mode === 'bridge') okBridge++;
    else if (r.ok) okProto++;
    else fail++;
  }
  refreshBadge();
  return { ok: true, total: send.length, okBridge, okProto, fail };
}
function EXT_CFG_DEFAULT(l) { return /\.(exe|zip|rar|7z|iso|apk|dmg|torrent)$/i.test(l.url) || l.kind === 'torrent'; }

async function activeTabId() {
  return new Promise(res => chrome.tabs.query({ active: true, currentWindow: true },
    tabs => res((tabs && tabs[0] && tabs[0].id) || null)));
}

/* ---------------------------------------------------------------- wizard pairing (§15.6 screen 2 → screen 3) */
async function pairWithCode(code) {
  const t0 = Date.now();
  // the browser permission prompt is part of the gesture that carried the code (§15.10)
  let host = await hasHostPermission();
  if (!host) host = await requestHostPermission();
  if (!host) return { ok: false, step: 0, reason: 'host-permission-denied' };
  Bridge.state = 'verifying';
  const steps = { host: true, version: true, port: false, token: false, handshake: false };
  let ports = [PORT_DEFAULT];
  for (let p = PORT_MIN; p <= PORT_MAX; p++) if (p !== PORT_DEFAULT) ports.push(p);
  for (const p of ports) {
    const alive = await Bridge.probePort(p);
    if (alive === 'no') continue;
    steps.port = true;
    Bridge.port = p;
    const pr = await Bridge.pair(p, code);
    if (!pr.ok) return { ok: false, step: 4, reason: pr.error || 'pair-failed', steps };
    steps.token = true;
    Bridge.token = pr.token;
    Bridge.version = pr.version;
    const r = await Bridge.signed('GET', '/ping');
    if (!r.ok) return { ok: false, step: 5, reason: r.error || 'handshake-failed', steps };
    steps.handshake = true;
    Bridge.state = 'connected'; Bridge.reason = 'ok';
    await Bridge.save();
    refreshBadge();
    return { ok: true, port: p, version: pr.version, ms: Date.now() - t0 };
  }
  return { ok: false, step: 3, reason: 'no-bridge', steps };
}

/* ---------------------------------------------------------------- notifications (optional permission) */
async function notify(title, message) {
  try {
    const granted = await chrome.permissions.contains({ permissions: ['notifications'] });
    if (!granted) return;
    chrome.notifications.create({
      type: 'basic', iconUrl: 'icons/icon128.png', title, message
    });
  } catch (e) { /* best-effort */ }
}

/* §6/§13 — adopt completed browser downloads: event-driven, gated on the OPTIONAL
   downloads permission + the user's opt-in toggle (§0: nothing runs by default). */
const adoptSeen = new Set();
if (chrome.downloads && chrome.downloads.onChanged) {
  chrome.downloads.onChanged.addListener(delta => {
    (async () => {
      if (!delta.state || delta.state.current !== 'complete') return;
      try {
        if (!await chrome.permissions.contains({ permissions: ['downloads'] })) return;
        const { cfg } = await stGet(['cfg']);
        if (!cfg || cfg.adopt !== true) return;
        if (adoptSeen.has(delta.id)) return;
        adoptSeen.add(delta.id);
        chrome.downloads.search({ id: delta.id }, items => {
          const it = items && items[0];
          if (!it || !it.filename) return;
          Bridge.ensure().then(up => { if (up) Bridge.adopt({ path: it.filename, sourceUrl: it.url || undefined }); });
        });
      } catch (e) { /* best-effort — adoption never lies about state */ }
    })();
  });
}

/* ---------------------------------------------------------------- event wiring */
chrome.runtime.onInstalled.addListener(() => { ensureMenu(); Bridge.load().then(() => Bridge.connect(false)).then(refreshBadge); });
chrome.runtime.onStartup.addListener(() => { ensureMenu(); Bridge.load().then(() => Bridge.connect(false)).then(refreshBadge); });

chrome.contextMenus.onClicked.addListener((info, tab) => {
  (async () => {
    const pageUrl = info.pageUrl || (tab && tab.url) || undefined;
    switch (info.menuItemId) {
      case 'a72-dl': {
        const url = info.linkUrl || info.srcUrl || info.pageUrl;
        if (!url) return;
        await sendCapture({ url, kind: kindFromUrl(url), referer: pageUrl });
        break;
      }
      case 'a72-dl-all':
        await sendAllPageLinks(pageUrl);
        break;
      case 'a72-cap': {
        const url = info.linkUrl || info.pageUrl;
        if (!url) return;
        await sendCapture({ url, kind: kindFromUrl(url), referer: pageUrl });
        break;
      }
      case 'a72-copy': {
        const url = info.linkUrl || info.pageUrl;
        if (!url) return;
        try { await navigator.clipboard.writeText(protocolUrl({ url, kind: kindFromUrl(url), referer: pageUrl })); }
        catch (e) { /* clipboard refused — honest: nothing copied */ }
        break;
      }
      case 'a72-open':
        await launchApp();
        break;
    }
    refreshBadge();
  })();
});

/* pending §13-1 fallback — event-driven re-check (alarms dropped by §0) */
async function drainPendingFallback() {
  while (pendingFallback.length) {
    const job = pendingFallback[0];
    if (Date.now() - job.at < 6000) break;          // give the OS handler its window first
    pendingFallback.shift();
    const up = await Bridge.connect(true);
    if (up) continue;                               // app took over — nothing to do
    if (await browserContinue(job.item)) {
      const { cfg } = await stGet(['cfg']);              // same cfg read as the other gated handlers
      if (!cfg || cfg.notifyStart !== true) continue;    // §15.7-4 — notify only on the user's opt-in
      await notify('AFRAIM72', 'The browser continues this download so nothing is lost.');
    }
  }
}

chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  (async () => {
    switch (msg && msg.type) {
      case 'a72-hi': {
        const { cfg } = await stGet(['cfg']);
        reply({
          enabled: !cfg || cfg.enabled !== false,
          cfg: cfg || {},
          perms: {
            host: await hasHostPermission(),
            downloads: await chrome.permissions.contains({ permissions: ['downloads'] }).catch(() => false),
            notifications: await chrome.permissions.contains({ permissions: ['notifications'] }).catch(() => false)
          },
          bridge: {
            state: Bridge.state, reason: Bridge.reason,
            port: Bridge.port, version: Bridge.version, paired: !!Bridge.token,
            connected: Bridge.state === 'connected'   // v2.6 (B1): drives the popup wake/exit footer swap
          }
        });
        break;
      }
      case 'a72-set': {
        const { cfg } = await stGet(['cfg']);
        const next = Object.assign({}, cfg || {}, msg.patch || {});
        await stSet({ cfg: next });
        ensureMenu();
        refreshBadge();
        reply({ ok: true, cfg: next });
        break;
      }
      case 'a72-reconnect': {
        const t0 = Date.now();
        await Bridge.connect(true);
        await refreshBadge();
        reply({ state: Bridge.state, reason: Bridge.reason, port: Bridge.port,
                version: Bridge.version, ms: Date.now() - t0 });
        break;
      }
      case 'a72-exit-app': {                          // v2.6 (B1): graceful engine exit
        const r = await Bridge.exitApp();
        refreshBadge();
        reply(Object.assign({ ok: !!(r && r.ok) }, r || {}));
        break;
      }
      case 'a72-wake': {                              // v2.6 (B1): wake/attach hidden via the wake host
        const w = await launchApp();
        refreshBadge();
        reply(w && w.ok ? { ok: true, running: !!w.running, started: !!w.started, port: w.port || null,
                            connected: Bridge.state === 'connected', reason: Bridge.reason }
                        : { ok: false, reason: 'wake-failed', connected: Bridge.state === 'connected', reason2: Bridge.reason });
        break;
      }
      case 'a72-send': {
        const out = await sendCapture(msg.item || {});
        reply(out);
        break;
      }
      case 'a72-queue': {
        const up = await Bridge.ensure();
        if (!up) { reply({ ok: false, reason: Bridge.reason, state: Bridge.state, port: Bridge.port }); break; }
        const q = await Bridge.queue();
        reply(q.ok ? { ok: true, items: q.items } : { ok: false, reason: 'queue-failed' });
        break;
      }
      case 'a72-pause-all': case 'a72-resume-all': {
        const r = msg.type === 'a72-pause-all' ? await Bridge.pauseAll() : await Bridge.resumeAll();
        refreshBadge();
        reply({ ok: r.ok });
        break;
      }
      case 'a72-open-app': {
        const out = await launchApp();
        reply(out);
        break;
      }
      case 'a72-pair-code': {
        const out = await pairWithCode(String(msg.code || ''));
        reply(out);
        break;
      }
      case 'a72-unpair': {
        await stSet({ bridge: {} });
        Bridge.port = null; Bridge.token = null; Bridge.version = null;
        Bridge.state = 'off'; Bridge.reason = 'not-probed';
        refreshBadge();
        reply({ ok: true });
        break;
      }
      case 'a72-perm-request': {
        // user-gesture gated (options toggles): downloads / notifications
        const perm = msg.perm === 'downloads' ? ['downloads']
                   : msg.perm === 'notifications' ? ['notifications'] : null;
        if (!perm) { reply({ ok: false, error: 'unknown-permission' }); break; }
        try { const granted = await chrome.permissions.request({ permissions: perm }); reply({ ok: granted }); }
        catch (e) { reply({ ok: false, error: 'denied' }); }
        break;
      }
      case 'a72-perm-drop': {
        const perm = msg.perm === 'downloads' ? ['downloads']
                   : msg.perm === 'notifications' ? ['notifications'] : null;
        if (!perm) { reply({ ok: false }); break; }
        try { await chrome.permissions.remove({ permissions: perm }); } catch (e) {}
        reply({ ok: true });
        break;
      }
      case 'a72-scan': {
        // K1-3: same master-toggle gate as sendCapture — no bridge touch, no page scan when off.
        const { cfg } = await stGet(['cfg']);
        if (cfg && cfg.enabled === false) { reply({ ok: false, reason: 'capture-disabled' }); break; }
        const scan = await collectTab(await activeTabId());
        reply(scan || { ok: false });
        drainPendingFallback();
        break;
      }
      case 'a72-fallback-drain': {
        await drainPendingFallback();
        reply({ ok: true });
        break;
      }
      default:
        reply({ ok: false, error: 'unknown-message' });
    }
  })();
  return true; // async reply
});

/* boot — event-driven (no alarms under §0): install/startup + every popup/menu touch.
 * v2.6 (B1): this boot reconnect is the build's de-facto poll (alarms are dropped by §0).
 * After a successful /app/exit exactly ONE cycle is skipped (suppressedAfterExit), the flag
 * then resets so explicit retries (Wake / retry button) still work normally. */
ensureMenu();
Bridge.load().then(() => {
  if (suppressedAfterExit) { suppressedAfterExit = false; return false; }  // skip one poll cycle
  return Bridge.connect(false);
}).then(refreshBadge);
