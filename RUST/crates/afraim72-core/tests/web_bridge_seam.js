'use strict';
/* The live-app seam test.
 *
 * bridge-real.js used to define rpc() inside its own IIFE and expose only window.A72.rpc,
 * while wiring.js and desktop.js call window.rpc directly. In the live app every one of
 * those calls fell through to Promise.reject(new Error("no rpc")) — the Statistics screen
 * could not read the engine at all — and shot mode hid it behind staged data.
 *
 * This harness loads the real files, in the order index.html loads them, into a stub
 * browser, and then calls the entry point the wiring calls. It fails if window.rpc is not
 * a function, if the call does not reach POST /rpc, or if the engine's answer does not
 * reach the caller.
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

function element() {
  return {
    textContent: '',
    title: '',
    value: '',
    style: {},
    classList: { add() {}, remove() {}, contains() { return false; }, toggle() {} },
    setAttribute() {},
    getAttribute() { return null; },
    appendChild() {},
    removeChild() {},
    remove() {},
    addEventListener() {},
    removeEventListener() {},
    querySelector() { return null; },
    querySelectorAll() { return []; },
    focus() {},
    click() {},
    innerHTML: ''
  };
}

global.window = global;
global.self = global;
global.location = { search: '', href: 'http://127.0.0.1:1/index.html', origin: 'http://127.0.0.1:1' };
global.document = {
  body: element(),
  head: element(),
  documentElement: Object.assign(element(), { getAttribute() { return 'ar'; }, setAttribute() {} }),
  querySelector() { return null; },
  querySelectorAll() { return []; },
  getElementById() { return null; },
  addEventListener() {},
  createElement() { return element(); },
  readyState: 'complete',
  cookie: ''
};
global.localStorage = { getItem() { return null; }, setItem() {}, removeItem() {} };
global.sessionStorage = { getItem() { return null; }, setItem() {}, removeItem() {} };
// node 22 exposes navigator as a getter-only global, so it has to be redefined, not assigned
try {
  Object.defineProperty(global, 'navigator', {
    value: { userAgent: 'node-seam-test', language: 'ar', clipboard: { writeText() { return Promise.resolve(); } } },
    configurable: true
  });
} catch (error) { /* keep whatever this node provides */ }
global.setInterval = function () { return 0; };
global.clearInterval = function () {};
global.setTimeout = function () { return 0; };
global.requestAnimationFrame = function () { return 0; };
global.addEventListener = function () {};
global.matchMedia = function () { return { matches: false, addListener() {}, addEventListener() {} }; };

const calls = [];
global.fetch = function (url, options) {
  calls.push({ url: String(url), options: options || {} });
  return Promise.resolve({
    ok: true,
    status: 200,
    json: function () { return Promise.resolve({ result: { items: [], version: '2.19.0' } }); }
  });
};

try {
  (0, eval)(src('bridge-real.js'));
} catch (error) {
  fail('bridge-real.js threw while loading: ' + ((error && error.stack) || error));
}

if (typeof window.rpc !== 'function') {
  fail('window.rpc is ' + typeof window.rpc + ' after bridge-real.js loaded, and that is the entry point wiring.js and desktop.js call');
}
if (!window.A72 || typeof window.A72.rpc !== 'function') {
  fail('window.A72.rpc is missing too, so neither seam exists');
}

Promise.resolve(window.rpc('state', {}))
  .then(function (result) {
    const hit = calls.filter(function (c) {
      return c.url === '/rpc' && c.options && c.options.method === 'POST';
    })[0];
    if (!hit) {
      fail('window.rpc did not POST to /rpc; fetch saw: ' + JSON.stringify(calls.map(function (c) { return c.url; })));
    }
    const body = JSON.parse(hit.options.body);
    if (body.method !== 'state') {
      fail('the rpc body carried method ' + body.method + ' instead of state');
    }
    if (!result || result.version !== '2.19.0') {
      fail('the engine answer did not reach the caller: ' + JSON.stringify(result));
    }
    try {
      (0, eval)(src('wiring.js'));
    } catch (error) {
      fail('wiring.js threw while loading: ' + ((error && error.stack) || error));
    }
    console.log('SEAM OK: window.rpc("state") POSTed /rpc and returned v' + result.version);
  })
  .catch(function (error) {
    fail('window.rpc rejected: ' + ((error && error.message) || error));
  });
