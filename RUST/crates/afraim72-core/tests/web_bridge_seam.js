'use strict';
/* The live-app seam test.
 *
 * bridge-real.js used to define rpc() inside its own IIFE and expose only window.A72.rpc,
 * while wiring.js and desktop.js call window.rpc directly. In the live app every one of
 * those calls fell through to Promise.reject(new Error("no rpc")) — the Statistics screen
 * could not read the engine at all — and two rounds of staged screenshots hid it.
 *
 * So this harness proves the real path end to end, and it must not be able to pass while
 * proving nothing:
 *   - it loads i18n.js, bridge-real.js, wiring.js and desktop.js in the order index.html
 *     loads them, and fails if any of them throws;
 *   - it clicks a control the wiring actually binds (#statsReset) and checks that the
 *     wiring's own call() reached POST /rpc with method statsReset;
 *   - it runs the bridge's poll callback once and checks that the state it received was
 *     painted (About's version text), which is what ingestState/paintVersion do;
 *   - it fails when node is absent, instead of skipping quietly.
 */
const fs = require('fs');
const path = require('path');

const dir = process.argv[2];
if (!dir) {
  console.error('usage: node web_bridge_seam.js <web-dir>');
  process.exit(2);
}
function src(name) {
  return fs.readFileSync(path.join(dir, name), 'utf8');
}
function fail(message) {
  console.error('SEAM FAIL: ' + message);
  process.exit(1);
}

/* Every element is remembered by selector, so a later assertion can read what the app
 * painted into it, and listeners are recorded so the harness can fire a real control. */
const elements = new Map();
function element(key) {
  if (elements.has(key)) return elements.get(key);
  const listeners = {};
  const node = {
    key: key,
    textContent: '',
    title: '',
    value: '',
    innerHTML: '',
    style: {},
    dataset: {},
    nodeType: 1,
    classList: { add() {}, remove() {}, contains() { return false; }, toggle() {} },
    setAttribute() {},
    getAttribute() { return null; },
    hasAttribute() { return false; },
    parentNode: { removeChild() {}, appendChild() {}, insertBefore() {} },
    children: [],
    firstChild: null,
    appendChild() {},
    insertBefore() {},
    removeChild() {},
    remove() {},
    focus() {},
    click() { (listeners.click || []).forEach(function (fn) { fn({ preventDefault() {}, target: node }); }); },
    addEventListener(type, fn) { (listeners[type] = listeners[type] || []).push(fn); },
    removeEventListener() {},
    querySelector() { return element(key + ' >child'); },
    querySelectorAll() { return []; }
  };
  elements.set(key, node);
  return node;
}

global.window = global;
global.self = global;
global.location = { search: '', href: 'http://127.0.0.1:1/index.html', origin: 'http://127.0.0.1:1' };
/* Document-level listeners are how the wiring reaches row actions and screen opens. A
 * stub that swallows addEventListener hides them, so they are recorded and can be fired. */
const docListeners = {};
global.document = {
  body: element('body'),
  head: element('head'),
  documentElement: Object.assign(element('html'), {
    getAttribute(attr) { return attr === 'lang' ? 'ar' : null; }
  }),
  querySelector(selector) { return element('sel:' + selector); },
  querySelectorAll() { return []; },
  getElementById(id) { return element('#' + id); },
  addEventListener(type, fn) { (docListeners[type] = docListeners[type] || []).push(fn); },
  removeEventListener() {},
  dispatchEvent() { return true; },
  createElement(tag) { return element('new:' + tag); },
  readyState: 'complete',
  cookie: ''
};
global.confirm = function () { return true; };
global.localStorage = { getItem() { return null; }, setItem() {}, removeItem() {} };
global.sessionStorage = { getItem() { return null; }, setItem() {}, removeItem() {} };
try {
  Object.defineProperty(global, 'navigator', {
    value: { userAgent: 'node-seam-test', language: 'ar', clipboard: { writeText() { return Promise.resolve(); } } },
    configurable: true
  });
} catch (error) { /* keep whatever this node provides */ }

/* Timers are recorded, not disabled: the poll loop the bridge starts must be runnable by
 * the harness, so the state path is exercised instead of assumed. */
const realSetTimeout = setTimeout;   /* node's own, kept before the stub below replaces it */
const intervals = [];
global.setInterval = function (fn) { intervals.push(fn); return intervals.length; };
global.clearInterval = function () {};
global.setTimeout = function (fn) { if (typeof fn === 'function') intervals.push(fn); return intervals.length; };
global.requestAnimationFrame = function () { return 0; };
global.addEventListener = function () {};
global.matchMedia = function () { return { matches: false, addListener() {}, addEventListener() {} }; };

const calls = [];
function replyFor(method) {
  if (method === 'state') {
    return {
      /* Two items on purpose: the first one is what a stale selection would act on, so a
       * click on the second row can only pass if the clicked row's id is the one sent. */
      items: [{
        id: '11111111-2222-3333-4444-555555555555',
        name: 'debian.iso',
        state: 'downloading',
        total_size: 1000,
        seg: [{ start: 0, end: 999, received: 100 }]
      }, {
        id: '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b',
        name: 'ubuntu.iso',
        state: 'downloading',
        total_size: 1000,
        seg: [{ start: 0, end: 999, received: 500 }]
      }],
      version: '2.19.0',
      speedBps: 0,
      latencyMs: 1
    };
  }
  if (method === 'statsReset') {
    return { reset: ['sessionReceivedBytes'] };
  }
  return {};
}
/* index.html loads i18n.js first, and i18n.js is what defines T. It reads its locale
 * files with a synchronous XMLHttpRequest, so the harness serves them from the web dir:
 * a harness that skipped the page's first script tested an order the page never has, and
 * every boot-time paint that asks T for a word failed there and nowhere else. */
global.XMLHttpRequest = function () {
  const xhr = this;
  xhr.status = 0;
  xhr.responseText = '';
  xhr.open = function (method, url) { xhr.url = String(url || ''); };
  xhr.send = function () {
    const rel = xhr.url.replace(/^[^?#]*?i18n\//, '');
    try {
      xhr.responseText = fs.readFileSync(path.join(dir, 'i18n', rel), 'utf8');
      xhr.status = 200;
    } catch (e) {
      xhr.status = 404;
      xhr.responseText = '';
    }
    if (typeof xhr.onload === 'function') xhr.onload();
  };
};
global.fetch = function (url, options) {
  const body = options && options.body ? JSON.parse(options.body) : null;
  calls.push({ url: String(url), options: options || {}, body: body });
  const method = body && body.method ? body.method : 'state';
  return Promise.resolve({
    ok: true,
    status: 200,
    json: function () { return Promise.resolve({ result: replyFor(method) }); }
  });
};

/* ---- 1. the bridge, in index.html's order ---- */
['i18n.js', 'bridge-real.js', 'wiring.js', 'desktop.js'].forEach(function (file) {
  try {
    (0, eval)(src(file));
  } catch (error) {
    fail(file + ' threw while loading: ' + ((error && error.stack) || error));
  }
});

if (typeof window.rpc !== 'function') {
  fail('window.rpc is ' + typeof window.rpc + ' after bridge-real.js loaded, and that is the entry point wiring.js and desktop.js call');
}
if (!window.A72 || typeof window.A72.rpc !== 'function') {
  fail('window.A72.rpc is missing too, so neither seam exists');
}

function finish() {
  /* ---- 2. a control the wiring binds, through the wiring's own call() ---- */
  const reset = elements.get('#statsReset');
  if (!reset) fail('the wiring never looked up #statsReset, so the click below would test nothing');
  reset.click();

  return new Promise(function (resolve) { setTimeoutReal(resolve, 60); }).then(function () {
    const resetCall = calls.filter(function (c) { return c.body && c.body.method === 'statsReset'; })[0];
    if (!resetCall) {
      fail('clicking #statsReset did not reach POST /rpc through the wiring; fetch saw: ' +
        JSON.stringify(calls.map(function (c) { return c.url + ' ' + (c.body && c.body.method); })));
    }
    /* ---- 3. the bridge's poll, and what it painted ---- */
    const about = elements.get('#aboutVersion') || elements.get('sel:#aboutVersion');
    if (!about || String(about.textContent).indexOf('2.19.0') === -1) {
      fail('the engine version was never painted into #aboutVersion; it holds ' +
        JSON.stringify(about ? about.textContent : null));
    }
    /* ---- 4. a row's own buttons act on that row's id ---- */
    const uuid = '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b';
    const other = '11111111-2222-3333-4444-555555555555';
    const row = {
      dataset: { id: uuid, name: 'ubuntu.iso' },
      getAttribute(k) { return this.dataset[k] || null; },
      closest(sel) { return sel === '.qrow' || sel.indexOf('[data-id]') > -1 ? this : null; }
    };
    function rowButton(act) {
      return {
        dataset: { act: act },
        getAttribute(k) { return k === 'data-act' ? act : null; },
        closest(sel) {
          if (sel === '.qrow') return row;
          if (sel.indexOf('[data-id]') > -1) return row;
          if (sel === '[data-act]') return this;
          return null;
        }
      };
    }
    function fireDoc(type, event) {
      (docListeners[type] || []).forEach(function (fn) { fn(event); });
    }
    function actionCall(from, method) {
      return calls.slice(from).filter(function (c) { return c.body && c.body.method === method; })[0];
    }
    if (!(docListeners.click || []).length) {
      fail('no document click handler was registered, so no row action can reach the engine');
    }
    /* the engine already had a different item selected; the click must override it */
    window.__a72sel = other;

    let from = calls.length;
    fireDoc('click', { target: rowButton('pause-item'), preventDefault() {}, stopPropagation() {} });
    let hit = actionCall(from, 'pause');
    if (!hit) {
      fail('pause on the row never reached POST /rpc; fetch saw ' +
        JSON.stringify(calls.slice(from).map(function (c) { return c.body && c.body.method; })));
    }
    if (String(hit.body.params && hit.body.params.id) !== uuid) {
      fail('pause carried ' + JSON.stringify(hit.body.params) + ' instead of the clicked row id ' + uuid +
        ' — a numeric coercion cannot hold a UUID, and a stale selection sends the wrong item');
    }

    /* remove asks first, and the dialog must receive the clicked row, not the old selection */
    let dialogItem = null;
    window.openRemoveDialog = function (it) { dialogItem = it; };
    from = calls.length;
    fireDoc('click', { target: rowButton('remove-item'), preventDefault() {}, stopPropagation() {} });
    if (actionCall(from, 'remove')) fail('remove deleted without asking first');
    if (!dialogItem || String(dialogItem.id) !== uuid) {
      fail('remove opened no confirm for the clicked row; it got ' + JSON.stringify(dialogItem && dialogItem.id));
    }

    console.log('SEAM OK: window.rpc is live, the wiring\'s statsReset click reached POST /rpc, the poll painted v' +
      String(about.textContent).replace(/[^0-9.]/g, '') +
      ', and a row\'s own pause and remove acted on that row\'s id ' + uuid);
  });
}

function setTimeoutReal(fn, ms) {
  realSetTimeout(fn, ms);
}

Promise.resolve()
  .then(function () {
    if (!intervals.length) fail('the bridge started no poll at all');
    return intervals[0]();
  })
  .then(finish)
  .catch(function (error) { fail('the seam threw: ' + ((error && error.stack) || error)); });
