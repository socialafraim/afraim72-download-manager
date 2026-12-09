/* AFRAIM72 Download Manager — i18n loader.
 *
 * One English source (i18n/locales/en.json), one file per language, and a fallback that
 * is explicit: a key missing from a locale renders the English text and is recorded in
 * A72I18N.state.missing, never as an empty box and never as the key name.
 *
 * Markup carries keys, not text:
 *   <h1 data-i18n="t.downloads"></h1>                 -> textContent
 *   <p data-i18n-html="t.some-line-with-markup"></p>  -> innerHTML
 *   <input data-i18n-attr="placeholder:t.search;title:t.search-title">
 * JS calls T("t.key", [a, b]) where the English string uses {0}, {1}.
 */
(function () {
  'use strict';

  var RTL = ['ar', 'he', 'fa', 'ur', 'ug', 'nko', 'yi'];
  var STORE = 'a72-lang';
  var BASE = 'i18n/';

  var state = {
    lang: 'en',
    dir: 'ltr',
    en: {},
    loc: {},
    missing: [],
    unresolved: [],
    loaded: false,
    loadError: null,
    languages: [],
  };

  function uniquePush(list, key) {
    if (list.indexOf(key) < 0) list.push(key);
  }

  // {0} positional slots; {{ and }} are literal braces.
  function format(text, vars) {
    if (text.indexOf('{') < 0) return text;
    return text.replace(/\{\{|\}\}|\{(\d+)\}/g, function (m, i) {
      if (m === '{{') return '{';
      if (m === '}}') return '}';
      if (!vars) return '';
      var v = vars[+i];
      return v === undefined || v === null ? '' : String(v);
    });
  }

  function T(key, vars) {
    if (typeof key !== 'string' || !key) return '';
    var s = state.loc[key];
    if (typeof s !== 'string' || s === '') {
      if (state.lang !== 'en') uniquePush(state.missing, key);
      s = state.en[key];
    }
    if (typeof s !== 'string' || s === '') {
      // Neither the locale nor the source has it: record loudly, render nothing.
      uniquePush(state.unresolved, key);
      return '';
    }
    return format(s, vars);
  }

  function getJSON(url, async, cb) {
    try {
      var x = new XMLHttpRequest();
      x.open('GET', url, !!async);
      if (async) {
        x.onload = function () {
          var data = null;
          try { data = JSON.parse(x.responseText); } catch (e) { data = null; }
          cb(data, x.status);
        };
        x.onerror = function () { cb(null, 0); };
        x.send(null);
        return null;
      }
      x.send(null);
      if (x.status === 200 || x.status === 0) return JSON.parse(x.responseText);
    } catch (e) {
      if (async) cb(null, -1);
      return null;
    }
    return null;
  }

  function isRTL(code) { return RTL.indexOf(code) >= 0; }

  function setDir(code) {
    state.dir = isRTL(code) ? 'rtl' : 'ltr';
    document.documentElement.setAttribute('lang', code);
    document.documentElement.setAttribute('dir', state.dir);
    var app = document.getElementById('app');
    if (app) app.setAttribute('dir', state.dir);
    if (document.body) document.body.setAttribute('dir', state.dir);
  }

  function apply(root) {
    root = root || document;
    var nodes = root.querySelectorAll('[data-i18n]');
    for (var i = 0; i < nodes.length; i++) {
      nodes[i].textContent = T(nodes[i].getAttribute('data-i18n'));
    }
    nodes = root.querySelectorAll('[data-i18n-html]');
    for (var j = 0; j < nodes.length; j++) {
      nodes[j].innerHTML = T(nodes[j].getAttribute('data-i18n-html'));
    }
    nodes = root.querySelectorAll('[data-i18n-attr]');
    for (var k = 0; k < nodes.length; k++) {
      var spec = nodes[k].getAttribute('data-i18n-attr');
      if (!spec) continue;
      var pairs = spec.split(';');
      for (var p = 0; p < pairs.length; p++) {
        var at = pairs[p].indexOf(':');
        if (at < 0) continue;
        var name = pairs[p].slice(0, at).trim();
        var key = pairs[p].slice(at + 1).trim();
        if (name && key) nodes[k].setAttribute(name, T(key));
      }
    }
  }

  function pickLang() {
    try {
      var q = new URLSearchParams(window.location.search).get('lang');
      if (q) return q;
    } catch (e) {}
    try {
      var saved = localStorage.getItem(STORE);
      if (saved) return saved;
    } catch (e) {}
    var nav = (navigator.language || 'en');
    if (state.languages.length) {
      var exact = state.languages.filter(function (l) { return l.code === nav; })[0];
      if (exact) return exact.code;
      var base = nav.split('-')[0];
      var loose = state.languages.filter(function (l) { return l.code.split('-')[0] === base; })[0];
      if (loose) return loose.code;
    }
    return 'en';
  }

  function loadLanguages() {
    var list = getJSON(BASE + 'languages.json');
    if (!list) return;
    // Only the locales that ship are offered. languages.json still lists the rest with their
    // measured coverage, but an English copy behind a language name is not a translation, so
    // it is never picked from the browser's language and never offered as a choice.
    state.languages = list.filter(function (l) { return l && l.offered !== false; });
    state.notOffered = list.filter(function (l) { return l && l.offered === false; });
  }

  function setLang(code, opts) {
    opts = opts || {};
    if (!code) code = 'en';
    var loc = getJSON(BASE + 'locales/' + code + '.json');
    if (!loc) {
      state.loadError = code;
      if (code !== 'en') {
        // A language that is listed but does not load must not silently show English as
        // if it were translated: record it, keep the UI readable in English.
        return false;
      }
      loc = {};
    }
    state.lang = code;
    state.loc = loc;
    state.missing = [];
    state.unresolved = [];
    setDir(code);
    apply(document);
    document.documentElement.setAttribute('data-i18n-lang', code);
    document.documentElement.setAttribute('data-i18n-missing', String(state.missing.length));
    try { localStorage.setItem(STORE, code); } catch (e) {}
    document.dispatchEvent(new CustomEvent('a72:locale', { detail: { lang: code, dir: state.dir } }));
    if (typeof window.__A72_RERENDER === 'function') {
      try { window.__A72_RERENDER(); } catch (e) {}
    }
    renderLanguageLists();
    return true;
  }

  /* ---- the two language lists: built from data, never typed ---- */
  /* The topbar submenu and the Settings table render the offered locales from
   * i18n/languages.json. The set, the order and each language's state come from that file, so a
   * language that is not offered cannot appear and the count a row shows is the measured one
   * rather than a number typed into the markup. A locale with no name key falls back to its own
   * name from the same file, so a new language can never silently disappear from the list. */
  var LANG_NAME_KEY = {
    en: 't.en-english', ar: 't.ar-arabic', fr: 't.fr-french', zh: 't.zh-chinese-simplified',
    hi: 't.hi-hindi', ru: 't.ru-russian', de: 't.de-german', it: 't.it-italian',
    es: 't.es-spanish', nl: 't.nl-dutch', pl: 't.pl-polish', sv: 't.sv-swedish',
    cs: 't.cs-czech', tr: 't.tr-turkish'
  };

  function escHtml(s) {
    return String(s === undefined || s === null ? '' : s)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  function langLabel(l) {
    var key = LANG_NAME_KEY[l.code];
    var html = key ? T(key) : '';
    return html || escHtml(l.native || l.code);
  }

  function langChips(l) {
    var out = [];
    if (l.code === 'en') out.push('<span class="chip static s-good" style="padding:2px 9px">' + escHtml(T('t.default')) + '</span>');
    if (l.dir === 'rtl') out.push('<span class="chip static" style="padding:2px 9px">' + escHtml(T('t.rtl')) + '</span>');
    out.push('<span class="chip static" style="padding:2px 9px">' + escHtml(l.translated) + '/' + escHtml(l.language_keys) + '</span>');
    return out.join(' ');
  }

  function renderLanguageLists() {
    var list = state.languages || [];
    if (!list.length) return;
    var cur = state.lang || 'en';
    var sub = document.getElementById('langSubList');
    if (sub) {
      sub.innerHTML = list.map(function (l) {
        return '<div class="ci-l' + (l.code === cur ? ' on' : '') + '" data-lang="' + escHtml(l.code) + '">' + langLabel(l) + '</div>';
      }).join('');
    }
    var body = document.getElementById('langTableBody');
    if (body) {
      body.innerHTML = list.map(function (l) {
        return '<tr' + (l.code === cur ? ' class="on"' : '') + '><td style="padding-left:14px">' + langLabel(l) + '</td><td>' + langChips(l) + '</td></tr>';
      }).join('');
    }
  }
  window.A72_RENDER_LANG_LISTS = renderLanguageLists;

  function boot() {
    loadLanguages();
    var en = getJSON(BASE + 'locales/en.json');
    if (en) {
      state.en = en;
      var code = pickLang();
      if (!setLang(code, { boot: true }) && code !== 'en') setLang('en', { boot: true });
      state.loaded = true;
      return;
    }
    // file:// (or a server that refuses sync XHR): fall back to async.
    getJSON(BASE + 'locales/en.json', true, function (data) {
      state.en = data || {};
      var code = pickLang();
      getJSON(BASE + 'locales/' + code + '.json', true, function (loc) {
        if (loc) { state.lang = code; state.loc = loc; } else { state.lang = 'en'; state.loc = {}; state.loadError = code; }
        setDir(state.lang);
        apply(document);
        document.documentElement.setAttribute('data-i18n-lang', state.lang);
        document.documentElement.setAttribute('data-i18n-missing', String(state.missing.length));
        state.loaded = true;
        document.dispatchEvent(new CustomEvent('a72:locale', { detail: { lang: state.lang, dir: state.dir } }));
      });
    });
  }

  window.T = T;
  window.A72I18N = {
    state: state,
    T: T,
    setLang: setLang,
    apply: apply,
    isRTL: isRTL,
    rtlCodes: RTL,
    format: format,
    boot: boot,
  };
  boot();
})();
