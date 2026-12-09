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
 *   - it loads bridge-real.js, then wiring.js, then desktop.js, in the order index.html
 *     loads them, and fails if any of the three throws;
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
global.document = {
  body: element('body'),
  head: element('head'),
  documentElement: Object.assign(element('html'), {
    getAttribute(attr) { return attr === 'lang' ? 'ar' : null; }
  }),
  querySelector(selector) { return element('sel:' + selector); },
  querySelectorAll() { return []; },
  getElementById(id) { return element('#' + id); },
  addEventListener() {},
  createElement(tag) { return element('new:' + tag); },
  readyState: 'complete',
  cookie: ''
};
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
    return { items: [], version: '2.19.0', speedBps: 0, latencyMs: 1 };
  }
  if (method === 'statsReset') {
    return { reset: ['sessionReceivedBytes'] };
  }
  return {};
}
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
['bridge-real.js', 'wiring.js', 'desktop.js'].forEach(function (file) {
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
    console.log('SEAM OK: window.rpc is live, the wiring\'s statsReset click reached POST /rpc, and the poll painted v' +
      String(about.textContent).replace(/[^0-9.]/g, ''));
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
