/*!
 * AFRAIM72 Connector 2.4.1 — background bridge client (Chrome MV3 + Firefox MV2)
 *
 * Talks to the AFRAIM72 desktop app over its signed local HTTP bridge:
 *   - default port 7272, fallback scan 7273..7290 (desktop must keep its fallback inside this range)
 *   - every call except /pair is HMAC-SHA256 signed:  METHOD \n PATH \n <unix-seconds> \n <nonce>
 *   - headers: X-A72-Time, X-A72-Nonce, X-A72-Sign  (Origin is sent by the browser and checked by the app)
 *   - /pair returns the bridge token when the app allows pairing (auto-pair ON by default)
 * Owner laws honored here: real verification only (never fake connected), honest fallbacks
 * (afraim72:// hand-off tab closes itself, browser finishes the download if the app cannot open).
 */
'use strict';

/* ---------------------------------------------------------------- shims */
const ACT = (typeof chrome !== 'undefined' && chrome.action) ? chrome.action
          : (typeof chrome !== 'undefined' && chrome.browserAction) ? chrome.browserAction : null;
const MENUS = (typeof chrome !== 'undefined' && chrome.contextMenus) ? chrome.contextMenus : null;

/* ---------------------------------------------------------------- config */
const PROTO = 1;
const PORT_DEFAULT = 7272;
const PORT_MIN = 7272, PORT_MAX = 7290;        // documented fallback range
const REQ_TIMEOUT = 1200;                       // ms — bridge is local, must answer fast
const TIME_WINDOW = 120;                        // seconds accepted by the app (documented)

/* ---------------------------------------------------------------- storage helpers (callback API = works MV2+MV3) */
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

/* ---------------------------------------------------------------- bridge client */
const Bridge = {
  port: null, token: null, version: null, connected: false, reason: 'not-probed',

  async load() {
    const v = await stGet(['bridge']);
    const b = v.bridge || {};
    this.port = b.port || null;
    this.token = b.token || null;
    this.version = b.version || null;
    this.connected = false;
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

  /** Signed request. Returns {ok, status, data}. Never fakes success. */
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
      this.connected = false; this.reason = 'unreachable';
      return { ok: false, status: 0, data: null, error: 'UNREACHABLE' };
    }
    if (res.status === 401 || res.status === 403) {
      this.connected = false;
      this.reason = res.status === 401 ? 'bad-signature' : 'rejected-origin';
      return { ok: false, status: res.status, data, error: this.reason };
    }
    if (!res.ok) return { ok: false, status: res.status, data, error: 'HTTP_' + res.status };
    this.connected = true; this.reason = 'ok';
    if (data && data.version) this.version = data.version;
    return { ok: true, status: res.status, data };
  },

  /** Unsigned bootstrap: ask the running app for the bridge token. */
  async pair(port) {
    try {
      const res = await fetchWithTimeout(`http://127.0.0.1:${port}/pair`, { method: 'GET' });
      if (!res.ok) return { ok: false, status: res.status };
      const data = await res.json().catch(() => null);
      if (!data || !data.token || data.proto !== PROTO) return { ok: false, status: res.status };
      return { ok: true, token: data.token, version: data.version || null };
    } catch (e) { return { ok: false, status: 0 }; }
  },

  /** Presence probe on one port (unsigned): a real bridge answers 401/403 to unsigned /ping. */
  async probePort(port) {
    try {
      const res = await fetchWithTimeout(`http://127.0.0.1:${port}/ping`, { method: 'GET' }, 700);
      return res.status === 401 || res.status === 403 ? 'alive' : (res.ok ? 'open' : 'no');
    } catch (e) { return 'no'; }
  },

  /** Verify the cached port, else discover: 7272 first, then 7273..7290. */
  async connect(force) {
    if (force) { this.connected = false; }
    if (this.port) {
      const r = await this.signed('GET', '/ping');
      if (r.ok) { await this.save(); return true; }
    }
    this.connected = false;
    let ports = [];
    if (this.port) ports.push(this.port);
    ports.push(PORT_DEFAULT);
    for (let p = PORT_MIN + 1; p <= PORT_MAX; p++) if (p !== this.port) ports.push(p);

    for (const p of ports) {
      const alive = await this.probePort(p);
      if (alive === 'no') continue;
      // a bridge lives here — get/refresh the token, then prove it with a signed ping
      this.port = p;
      let r = await this.signed('GET', '/ping');
      if (!r.ok && (r.error === 'NO_TOKEN' || r.status === 401 || r.status === 403)) {
        const pr = await this.pair(p);
        if (pr.ok) { this.token = pr.token; this.version = pr.version; r = await this.signed('GET', '/ping'); }
        else this.reason = pr.status === 403 ? 'pairing-closed' : 'pair-failed';
      }
      if (r.ok) { this.connected = true; this.reason = 'ok'; await this.save(); return true; }
    }
    this.port = null; this.connected = false;
    this.reason = this.reason === 'ok' ? 'no-bridge' : this.reason;
    await this.save();
    return false;
  },

  async ensure() {
    if (this.connected && this.token && this.port) return true;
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
      ext: 'connector-2.4.1'
    };
    return this.signed('POST', '/add', body);
  },
  async pauseAll() { return this.signed('POST', '/pause-all', {}); },
  async resumeAll() { return this.signed('POST', '/resume-all', {}); },
  async adopt(payload) { return this.signed('POST', '/adopt', payload); }
};

/* ---------------------------------------------------------------- badge (real counts only) */
async function refreshBadge() {
  if (!ACT) return;
  const { cfg } = await stGet(['cfg']);
  const enabled = !cfg || cfg.enabled !== false;
  if (!enabled) {
    ACT.setBadgeText({ text: '' });
    ACT.setBadgeBackgroundColor({ color: '#97A1B8' });
    return;
  }
  let n = 0;
  if (Bridge.connected) {
    const q = await Bridge.queue();
    if (q.ok) n = q.items.filter(i => i.state === 'active' || i.state === 'paused' || !i.state).length;
  }
  await ACT.setBadgeBackgroundColor({ color: '#1B70DB' });
  await ACT.setBadgeText({ text: n > 0 ? (n > 99 ? '99+' : String(n)) : '' });
}

/* ---------------------------------------------------------------- context menu */
function ensureMenu() {
  if (!MENUS) return;
  stGet(['cfg']).then(({ cfg }) => {
    const enabled = !cfg || cfg.enabled !== false;
    MENUS.removeAll(() => {
      MENUS.create({
        id: 'a72-dl',
        title: 'Download with AFRAIM72',
        contexts: ['link', 'page', 'video', 'audio', 'frame'],
        enabled
      });
    });
  });
}

/* ---------------------------------------------------------------- sending (bridge -> protocol -> browser) */
function protocolUrl(item) {
  const q = new URLSearchParams();
  q.set('url', item.url);
  if (item.name) q.set('name', item.name);
  if (item.referer) q.set('referer', item.referer);
  if (item.kind) q.set('kind', item.kind);
  if (item.part) { q.set('from', String(item.part.from)); q.set('to', String(item.part.to)); }
  return 'afraim72://download?' + q.toString();
}

function handOffTab(url, ttlMs = 4000) {
  chrome.tabs.create({ url, active: false }, tab => {
    if (!tab) return;
    const name = 'a72-close-' + tab.id;
    chrome.alarms.create(name, { when: Date.now() + ttlMs });
    const lim = chrome.alarms.onAlarm.addListener(al => {
      if (al.name === name) {
        chrome.tabs.get(tab.id, t => {
          // close the empty hand-off tab only if the OS handler left it alone
          if (chrome.runtime.lastError || (t && (t.url || '').startsWith('afraim72://'))) {
            try { chrome.tabs.remove(tab.id); } catch (e) {}
          }
        });
        chrome.alarms.onAlarm.removeListener(lim);
      }
    });
  });
}

/** Send one capture. Order: signed bridge -> afraim72:// hand-off -> browser itself. */
async function sendCapture(item, tabId) {
  const up = await Bridge.ensure();
  if (up) {
    const r = await Bridge.add(item);
    if (r.ok) {
      refreshBadge();
      return { ok: true, mode: 'bridge', position: r.data && r.data.position };
    }
    if (r.status !== 401 && r.status !== 403) {
      // real rejection from the app — surface it honestly
      return { ok: false, mode: 'bridge', error: (r.data && r.data.error) || ('HTTP_' + r.status) };
    }
  }
  // app closed / rejected token — try the protocol handler (auto-launch), tell the tab honestly
  handOffTab(protocolUrl(item));
  const canBrowserFallback = /^https?:/i.test(item.url || '');
  // give the OS handler a moment, then if the app did NOT appear, let the browser finish it
  chrome.alarms.create('a72-fallback-' + nonceHex(4), { when: Date.now() + 6000 });
  pendingFallback.push({ item, tabId, at: Date.now() });
  return {
    ok: true, mode: 'protocol',
    note: canBrowserFallback ? 'browser-continues-if-app-missing' : 'needs-app',
    reason: Bridge.reason
  };
}

const pendingFallback = [];

/* ---------------------------------------------------------------- downloads adoption */
const adoptSeen = new Set();
chrome.downloads.onChanged && chrome.downloads.onChanged.addListener(async delta => {
  if (!delta.state || delta.state.current !== 'complete') return;
  const { cfg } = await stGet(['cfg']);
  if (!cfg || cfg.adopt !== true) return;             // opt-in per Settings ▸ Browser integration
  if (adoptSeen.has(delta.id)) return;
  adoptSeen.add(delta.id);
  chrome.downloads.search({ id: delta.id }, async items => {
    const it = items && items[0];
    if (!it || !it.filename) return;
    if (await Bridge.ensure()) {
      Bridge.adopt({ path: it.filename, sourceUrl: it.url || undefined });
    }
  });
});

/* ---------------------------------------------------------------- alarms */
chrome.alarms.onAlarm.addListener(al => {
  if (al.name === 'a72-poll') {
    Bridge.ensure().then(refreshBadge);
    return;
  }
  if (al.name.startsWith('a72-fallback-')) {
    // the app had a chance to appear; if it did not, the browser continues the download itself
    Bridge.connect(true).then(async up => {
      if (up) { refreshBadge(); return; }                       // app took over — nothing to do
      const job = pendingFallback.shift();
      if (!job) return;
      if (/^https?:/i.test(job.item.url || '')) {
        try { chrome.downloads.download({ url: job.item.url, saveAs: false }); } catch (e) {}
        if (job.tabId) chrome.tabs.sendMessage(job.tabId, {
          type: 'a72-toast', tone: 'warn',
          title: 'AFRAIM72 not running',
          line: 'The browser continues this download so nothing is lost.'
        }).catch(() => {});
      }
    });
  }
});

/* ---------------------------------------------------------------- messages (popup + content) */
chrome.runtime.onMessage.addListener((msg, sender, reply) => {
  (async () => {
    switch (msg && msg.type) {
      case 'a72-hi': {
        const { cfg } = await stGet(['cfg']);
        reply({
          enabled: !cfg || cfg.enabled !== false,
          adopt: !!(cfg && cfg.adopt),
          bridge: {
            connected: Bridge.connected, port: Bridge.port,
            version: Bridge.version, reason: Bridge.reason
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
        chrome.tabs.query({}, tabs => tabs.forEach(t =>
          t.id && chrome.tabs.sendMessage(t.id, { type: 'a72-cfg', enabled: next.enabled !== false }).catch(() => {})));
        reply({ ok: true, cfg: next });
        break;
      }
      case 'a72-reconnect': {
        await Bridge.connect(true);
        refreshBadge();
        reply({ connected: Bridge.connected, port: Bridge.port, version: Bridge.version, reason: Bridge.reason });
        break;
      }
      case 'a72-send': {
        const item = msg.item || {};
        const out = await sendCapture(item, sender.tab ? sender.tab.id : msg.tabId);
        reply(out);
        break;
      }
      case 'a72-queue': {
        const up = await Bridge.ensure();
        if (!up) { reply({ ok: false, reason: Bridge.reason, port: Bridge.port }); break; }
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
        handOffTab('afraim72://open', 3000);
        reply({ ok: true });
        break;
      }
      default:
        reply({ ok: false, error: 'unknown-message' });
    }
  })();
  return true; // async reply
});

/* ---------------------------------------------------------------- lifecycle */
chrome.runtime.onInstalled.addListener(() => { ensureMenu(); chrome.alarms.create('a72-poll', { periodInMinutes: 1 }); });
chrome.runtime.onStartup.addListener(() => { ensureMenu(); chrome.alarms.create('a72-poll', { periodInMinutes: 1 }); });
ensureMenu();
Bridge.load().then(() => Bridge.connect(false)).then(refreshBadge);
