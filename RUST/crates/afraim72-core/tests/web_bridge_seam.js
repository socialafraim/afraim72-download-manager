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
/* Every node the app creates, in creation order — a select and its options are separate
 * nodes, so a shared stub per tag could not tell one picker's options from another's. */
const created = [];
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
    /* renderTorrentDetails reaches the panel through host.parentElement and hides the
     * kit's staged children; a stub without it made the whole render throw. */
    parentElement: { querySelector() { return null; }, appendChild() {}, removeChild() {}, children: [] },
    children: [],
    firstChild: null,
    appendChild(child) { if (child) node.appended.push(child); },
    insertBefore() {},
    removeChild() {},
    remove() {},
    focus() {},
    click() { (listeners.click || []).forEach(function (fn) { fn({ preventDefault() {}, target: node }); }); },
    /* change/input listeners are how a picker reports a choice; fire(type) runs them so
     * the harness can drive a real control instead of calling the handler directly. */
    fire(type) { (listeners[type] || []).forEach(function (fn) { fn({ preventDefault() {}, stopPropagation() {}, target: node }); }); },
    appended: [],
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
  createElement(tag) {
    const node = element('new:' + tag + ':' + created.length);
    node.tag = tag;
    created.push(node);
    /* keep the old first-of-its-tag key working for the earlier steps */
    if (!elements.has('new:' + tag)) elements.set('new:' + tag, node);
    return node;
  },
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
  if (method === 'torrentList') {
    return { jobs: [{ id: '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b', infohash: 'aa11', name: 'ubuntu.iso' }] };
  }
  if (method === 'torrentDetails') {
    return {
      id: '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b', infohash: 'aa11', name: 'ubuntu.iso',
      state: 'Seeding', seed_ratio: 1.5, seed_minutes: 60, seeded_bytes: 20, seed_elapsed_secs: 90,
      files: [{ name: 'a.bin', size: 10, priority: 1 }], trackers: [], peers: []
    };
  }
  if (method === 'torrentRecheck') {
    return { state: 'Checking' };
  }
  if (method === 'ytDlpStatus') {
    /* the engine's own detection on a machine without the binary */
    return {
      ytDlp: {
        name: 'yt-dlp', available: false, source: 'absent', path: null, version: null,
        reason: 'yt-dlp is not installed in this environment'
      },
      ffmpeg: { name: 'ffmpeg', available: false, source: 'absent', path: null, version: null, reason: 'ffmpeg is not installed in this environment' }
    };
  }
  if (method === 'ytDlpInstall') {
    return { name: 'yt-dlp', path: 'C:\\Users\\x\\AppData\\Roaming\\Afraim72\\bin\\yt-dlp.exe', version: '2026.10.30' };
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

    /* ---- 5. the torrent-details Recheck button reaches torrentRecheck ---- */
    if (!window.a72Screens || typeof window.a72Screens.torrentDetails !== 'function') {
      fail('the wiring exposes no torrentDetails entry point, so the dialog cannot be filled');
    }
    const before = calls.length;
    return window.a72Screens.torrentDetails().then(function () {
      const button = elements.get('new:button');
      if (!button) fail('the torrent details render created no button, so nothing asks the engine to recheck');
      button.click();
      return new Promise(function (resolve) { setTimeoutReal(resolve, 60); });
    }).then(function () {
      const hit = calls.slice(before).filter(function (c) { return c.body && c.body.method === 'torrentRecheck'; })[0];
      if (!hit) {
        fail('the Recheck button never reached POST /rpc torrentRecheck; fetch saw ' +
          JSON.stringify(calls.slice(before).map(function (c) { return c.body && c.body.method; })));
      }
      if (String(hit.body.params && hit.body.params.id) !== '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b') {
        fail('torrentRecheck carried ' + JSON.stringify(hit.body.params) + ' instead of the rendered torrent id');
      }
    }).then(function () {
      /* ---- 6. the torrent content picker offers the engine's own scale ---- */
      const selects = created.filter(function (n) { return n.tag === 'select'; });
      if (!selects.length) {
        fail('the torrent details panel drew no priority control, so the file list is decoration');
      }
      const opts = created.filter(function (n) { return n.tag === 'option'; });
      const values = opts.map(function (o) { return Number(o.value); });
      if (values.indexOf(-1) === -1) {
        fail('the picker offers no skip (-1) option; the engine reads 0 as the lowest priority and still downloads, so a control labelled skip would lie. options were ' + JSON.stringify(values));
      }
      const offScale = values.filter(function (v) { return v < -1 || v > 2; });
      if (offScale.length) {
        fail('the picker offers ' + JSON.stringify(offScale) + ' which the engine silently clamps; its scale is -1..2');
      }
      if (!opts.some(function (o) { return Number(o.value) === 1 && o.selected; })) {
        fail('no option was marked selected for the priority 1 the engine reported; the control would show a value the engine never sent');
      }
      const picker = selects[0];
      picker.value = '-1';
      picker.fire('change');
      return new Promise(function (resolve) { setTimeoutReal(resolve, 60); });
    }).then(function () {
      /* ---- 7. the About row for yt-dlp is the engine's detection, not a staged chip ---- */
      const state = element('#updState-ytdlp');
      const shown = String(state.textContent);
      if (/2026\.10\.30/.test(shown)) {
        fail('the About row still shows the staged yt-dlp version 2026.10.30; the engine said it is not installed. row read: ' + JSON.stringify(shown));
      }
      if (shown.indexOf('not installed') === -1) {
        fail('the About row does not carry the engine\'s own reason; row read: ' + JSON.stringify(shown));
      }
      /* rule 6: no version text written into the page — the ffmpeg row and both About
       * chips are painted from the same engine answer, and the page ships them empty. */
      const ffRow = String(element('#updState-ffmpeg').textContent);
      if (ffRow.indexOf('not installed') === -1) {
        fail('the FFmpeg row does not carry the engine\'s own answer; row read: ' + JSON.stringify(ffRow));
      }
      ['#vchip-ytdlp', '#vchip-ffmpeg'].forEach(function (sel) {
        const chip = String(element(sel).textContent);
        if (/2026\.10\.30|7\.1\b/.test(chip)) {
          fail('the About chip ' + sel + ' still carries a written-in version; chip read: ' + JSON.stringify(chip));
        }
      });
      const install = element('#updInstall-ytdlp');
      if (!install) fail('the yt-dlp row drew no install control, so a machine without the binary has no way to get it');
      if (install.style.display === 'none') {
        fail('the install control stays hidden although the engine reported yt-dlp absent');
      }
      if (!window.a72Screens || typeof window.a72Screens.tools !== 'function') {
        fail('the wiring exposes no tools entry point, so the About row cannot be refreshed from the engine');
      }
      return window.a72Screens.tools().then(function () {
        const again = String(element('#updState-ytdlp').textContent);
        if (again.indexOf('not installed') === -1) {
          fail('refreshing the About row lost the engine\'s answer; row read: ' + JSON.stringify(again));
        }
        install.click();
        return new Promise(function (resolve) { setTimeoutReal(resolve, 60); });
      });
    }).then(function () {
      const installed = calls.filter(function (c) { return c.body && c.body.method === 'ytDlpInstall'; })[0];
      if (!installed) {
        fail('the yt-dlp install control never reached POST /rpc ytDlpInstall; fetch saw ' +
          JSON.stringify(calls.map(function (c) { return c.body && c.body.method; })));
      }
    }).then(function () {
      /* ---- 8. the seed rule and Stop seeding reach the engine ---- */
      const from = calls.length;
      return window.a72Screens.torrentDetails().then(function () {
        const byId = function (id) {
          return created.filter(function (n) { return n.id === id; }).pop();
        };
        const stop = byId('tdStopSeed');
        if (!stop) {
          fail('a job the engine reports as Seeding drew no Stop seeding control, so the badge cannot be acted on');
        }
        stop.click();
        const ratio = byId('tdSeedRatio');
        const minutes = byId('tdSeedMinutes');
        const save = byId('tdSaveSeedRule');
        if (!ratio || !minutes || !save) {
          fail('the seed rule fields are missing from the details panel');
        }
        if (String(ratio.value) !== '1.5' || String(minutes.value) !== '60') {
          fail('the seed fields show ' + JSON.stringify([ratio.value, minutes.value]) + ' instead of the engine\'s 1.5 and 60');
        }
        ratio.value = '2';
        minutes.value = '30';
        save.click();
        return new Promise(function (resolve) { setTimeoutReal(resolve, 80); });
      }).then(function () {
        const stopCall = calls.slice(from).filter(function (c) { return c.body && c.body.method === 'torrentStopSeed'; })[0];
        if (!stopCall || String(stopCall.body.params && stopCall.body.params.id) !== '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b') {
          fail('Stop seeding did not reach POST /rpc torrentStopSeed with the rendered id; saw ' +
            JSON.stringify(calls.slice(from).map(function (c) { return c.body && c.body.method; })));
        }
        const ruleCall = calls.slice(from).filter(function (c) { return c.body && c.body.method === 'torrentSetSeedRule'; })[0];
        if (!ruleCall) {
          fail('saving the seed rule did not reach POST /rpc torrentSetSeedRule');
        }
        const p = ruleCall.body.params || {};
        if (Number(p.ratio) !== 2 || Number(p.minutes) !== 30 || String(p.id) !== '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b') {
          fail('torrentSetSeedRule carried ' + JSON.stringify(p));
        }
      });
    }).then(function () {
      const pick = calls.filter(function (c) { return c.body && c.body.method === 'torrentSetFilesPriority'; })[0];
      if (!pick) {
        fail('choosing a priority never reached POST /rpc torrentSetFilesPriority; fetch saw ' +
          JSON.stringify(calls.map(function (c) { return c.body && c.body.method; })));
      }
      const sent = pick.body.params || {};
      if (String(sent.infohash) !== 'aa11') {
        fail('torrentSetFilesPriority carried infohash ' + JSON.stringify(sent.infohash) + ' instead of the rendered job (aa11)');
      }
      const pair = (sent.priorities || [])[0] || {};
      if (Number(pair.index) !== 0 || Number(pair.priority) !== -1) {
        fail('choosing skip sent ' + JSON.stringify(sent.priorities) + ' instead of {index:0, priority:-1}');
      }
      console.log('SEAM OK: window.rpc is live, the statsReset click reached POST /rpc, the poll painted v' +
        String(about.textContent).replace(/[^0-9.]/g, '') +
        ', a row pause and remove acted on that row id ' + uuid +
        ', the Recheck button reached torrentRecheck for ' + '0b9c1d2e-3f40-4a51-8b62-7c8d9e0f1a2b' +
        ', the content picker offered the -1..2 scale and sent skip as priority -1 for file 0' +
        ', the About row carried the engine\'s own yt-dlp answer and its install control reached ytDlpInstall' +
        ', and the seed rule row showed the engine\'s 1.5/60 and its Stop seeding and save controls reached torrentStopSeed and torrentSetSeedRule');
    });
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
