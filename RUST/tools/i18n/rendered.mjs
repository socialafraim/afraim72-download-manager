// Rendered per-screen test: opens every screen in a real browser and reads the text that
// actually renders, then compares it to the English render and to the allow-list.
//   node rendered.mjs [--lang ar,fr] [--json]
// A screen is opened by clicking the same control a user clicks (openDialog / switchSet),
// not by reading the markup, so strings a renderer builds are counted where they land.
'use strict';
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { execFile } from 'node:child_process';

import { WEB, I18N, META, LOCALES, LANG } from './paths.mjs';
const CHROME = process.env.CHROME || 'google-chrome';
const args = process.argv.slice(2);
const only = (args.find((a) => a.startsWith('--lang=')) || '').slice(7).split(',').filter(Boolean);
const asJson = args.includes('--json');

const SETTINGS_PAGES = ['general', 'connection', 'downloads', 'categories', 'queues', 'browser', 'language', 'appearance', 'security', 'rss'];
const DIALOGS = ['pairwizard', 'addurl', 'torrent', 'torrentfiles', 'video', 'videoinfo', 'progress', 'nospace', 'changed', 'about', 'upd', 'delete', 'stats', 'torrentdetails', 'cli', 'scheduler', 'browser', 'browserctx'];

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'application/javascript', '.json': 'application/json', '.css': 'text/css', '.svg': 'image/svg+xml' };

const HARNESS = `<!doctype html><meta charset="utf-8"><title>harness</title>
<pre id="out">pending</pre>
<script>
var SCREENS = __SCREENS__;
var LANG = new URLSearchParams(location.search).get('lang') || 'en';
var f = document.createElement('iframe');
f.style.cssText = 'width:1400px;height:900px;border:0';
f.src = '/index.html?lang=' + LANG;
document.body.appendChild(f);
function visible(el){
  if (!el.getClientRects().length) return false;
  var s = f.contentWindow.getComputedStyle(el);
  return s.visibility !== 'hidden' && s.display !== 'none' && +s.opacity !== 0;
}
function textsIn(root){
  var w = f.contentWindow, out = [];
  var walker = w.document.createTreeWalker(root, 4 /* TEXT */, null);
  var n;
  while ((n = walker.nextNode())) {
    var t = (n.nodeValue || '').replace(/\\s+/g, ' ').trim();
    if (!t) continue;
    var p = n.parentElement;
    if (!p || !visible(p)) continue;
    if (p.closest('script,style')) continue;
    out.push(t);
  }
  return out;
}
/* Every visible element's own text, in document order, including the empty ones. textsIn
 * drops empty nodes, so a string that resolved to nothing reads there as "no string here"
 * and a blank sails through. Comparing this list element by element against the English
 * render is what turns "the word vanished" into a defect. */
function cellsIn(root){
  var out = [], all = root.querySelectorAll('*'), seen = {};
  for (var i = 0; i < all.length; i++) {
    var el = all[i];
    if (!visible(el)) continue;
    if (el.closest('script,style')) continue;
    /* A cell is identified by the key it carries, not by its position: an RTL run can add an
       element and shift every index, and an index comparison then reports blanks that are
       only a shifted read. Keyed by attribute, the same element is the same cell in every
       language. */
    var key = el.getAttribute('data-i18n') || el.getAttribute('data-i18n-html') ||
              (el.id ? '#' + el.id : '') ||
              (el.getAttribute('data-i18n-attr') ? 'attr:' + el.getAttribute('data-i18n-attr') : '');
    if (!key) continue;
    seen[key] = (seen[key] || 0) + 1;
    var own = '';
    for (var c = el.firstChild; c; c = c.nextSibling) if (c.nodeType === 3) own += c.nodeValue;
    out.push([key + '#' + seen[key], own.replace(/\\s+/g, ' ').trim()]);
  }
  return out;
}
function once(fn, tries){
  tries = tries || 0;
  var w = f.contentWindow;
  if (w && w.A72I18N && w.A72I18N.state && w.A72I18N.state.loaded) { setTimeout(fn, 60); return; }
  if (tries > 200) { document.getElementById('out').textContent = 'TIMEOUT booting'; return; }
  setTimeout(function(){ once(fn, tries + 1); }, 25);
}
once(function(){
  var w = f.contentWindow, doc = w.document;
  var result = {};
  var i = 0;
  function next(){
    if (i >= SCREENS.length) {
      document.getElementById('out').textContent = JSON.stringify(result);
      return;
    }
    var s = SCREENS[i++];
    var openError = null;
    try {
      if (s.kind === 'main') { if (w.closeAllDialogs) w.closeAllDialogs(); }
      else if (s.kind === 'settings') { w.openDialog('settings'); w.switchSet(s.name); }
      else { w.openDialog(s.name); }
    } catch (e) { openError = String((e && e.message) || e); }
    setTimeout(function(){
      var root = s.kind === 'main' ? doc.body : (doc.getElementById(s.kind === 'settings' ? 'dlg-settings' : 'dlg-' + s.name) || doc.body);
      result[s.id] = textsIn(root);
      result[s.id + '__cells'] = cellsIn(root);
      if (openError) result[s.id + '__error'] = openError;
      setTimeout(next, 30);
    }, 90);
  }
  next();
});
</script>`;

function screens() {
  const list = [{ id: 'main', kind: 'main' }];
  for (const p of SETTINGS_PAGES) list.push({ id: 'settings:' + p, kind: 'settings', name: p });
  for (const d of DIALOGS) list.push({ id: 'dlg-' + d, kind: 'dialog', name: d });
  return list;
}

function serve(html) {
  const server = http.createServer((req, res) => {
    const url = decodeURIComponent((req.url || '/').split('?')[0]);
    if (url === '/__harness.html') { res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }); res.end(html); return; }
    const rel = url === '/' ? 'index.html' : url.replace(/^\/+/, '');
    if (rel.includes('..')) { res.writeHead(404); res.end('no'); return; }
    // red-first case: A72_BREAK=<code> withholds that locale file, which is what a run that never applied it looks like
    if (process.env.A72_BREAK && rel === 'lang/locales/' + process.env.A72_BREAK + '.json') { res.writeHead(404); res.end('withheld'); return; }
    const file = rel.startsWith('lang/') ? path.join(LANG, rel.slice(5)) : path.join(WEB, rel);
    fs.readFile(file, (err, buf) => {
      if (err) { res.writeHead(404); res.end('not found'); return; }
      res.writeHead(200, { 'Content-Type': TYPES[path.extname(file)] || 'application/octet-stream' });
      res.end(buf);
    });
  });
  return new Promise((r) => server.listen(0, '127.0.0.1', () => r(server)));
}

function dump(url) {
  return new Promise((resolve) => {
    execFile(CHROME, ['--headless=new', '--disable-gpu', '--no-sandbox', '--disable-dev-shm-usage', '--virtual-time-budget=30000', '--dump-dom', url], { maxBuffer: 128 * 1024 * 1024, timeout: 120000 }, (err, stdout) => resolve(stdout || ''));
  });
}

const unescapeHtml = (s) => s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&amp;/g, '&');

const languages = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8')).map((l) => l.code);
// default: every offered language, so the gate in CI covers all of them, not a hand-picked pair
const registryAll = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
const targets = only.length ? only : registryAll.filter((l) => l.offered && l.code !== 'en').map((l) => l.code);

const harnessHtml = HARNESS.replace('__SCREENS__', JSON.stringify(screens()));
const server = await serve(harnessHtml);
const port = server.address().port;

async function run(lang) {
  const dom = await dump(`http://127.0.0.1:${port}/__harness.html?lang=${lang}`);
  const m = /<pre id="out">([\s\S]*?)<\/pre>/.exec(dom);
  if (!m) return { error: 'no harness output' };
  const raw = unescapeHtml(m[1]);
  if (raw === 'pending') return { error: 'harness did not finish' };
  if (/^TIMEOUT/.test(raw)) return { error: raw };
  try { return JSON.parse(raw); } catch (e) { return { error: 'unparsable: ' + raw.slice(0, 120) }; }
}

const allow = JSON.parse(fs.readFileSync(path.join(META, 'allow-english.json'), 'utf8')).strings;
const allowText = new Set(Object.values(allow).map((v) => v.en));
const isData = (t) => !/\p{L}/u.test(t) || allowText.has(t);

/* A painted string that is byte-identical to its English source is a MISS. The only excuse
 * is a written one: the language names that exact string in locales/<code>.same.json with a
 * reason ("Audio" is the French word too), or it is on the allow-list. A same-list that is a
 * bare array of keys excuses nothing, because nobody had to say why. */
const enSource = JSON.parse(fs.readFileSync(path.join(I18N, 'locales', 'en.json'), 'utf8'));
const sameTexts = {};
for (const lang of targets) {
  const set = new Set();
  const file = path.join(I18N, 'locales', lang + '.same.json');
  if (fs.existsSync(file)) {
    const raw = JSON.parse(fs.readFileSync(file, 'utf8'));
    for (const [k, why] of Object.entries(raw)) {
      if (Array.isArray(raw)) break;
      if (typeof why === 'string' && why.trim() && typeof enSource[k] === 'string') set.add(enSource[k]);
    }
  }
  sameTexts[lang] = set;
}
const strict = args.includes('--strict');

const en = await run('en');
if (process.env.A72_DEBUG) console.error('EN:', JSON.stringify(en).slice(0, 600));
const results = {};
for (const lang of targets) results[lang] = await run(lang);
server.close();

// Each language is counted against its OWN rendered strings, not another language's: the first
// language listed used to be the baseline for all of them, so one language's extra or missing
// string failed the next one's count (nl,cs,sv and pl,tr failed that way while each passed alone).
const rows = [];
for (const s of screens()) {
  const enTexts = new Set((Array.isArray(en[s.id]) ? en[s.id] : []).filter((t) => typeof t === 'string'));
  const row = { screen: s.id, rendered: 0, allowed: 0, untranslated: [], blank: {}, blankKeys: [], total: {} };
  for (const lang of targets) { row[lang] = 0; row.total[lang] = 0; row.blank[lang] = 0; }
  for (const lang of targets) {
    const own = (results[lang] || {})[s.id];
    if (!Array.isArray(own)) { row.error = (results[lang] || {}).error || 'screen missing'; continue; }
    for (const t of new Set(own.filter((x) => typeof x === 'string'))) {
      if (isData(t)) { if (lang === targets[0]) row.allowed++; continue; }
      row.total[lang]++;
      if (!enTexts.has(t) || sameTexts[lang].has(t)) row[lang]++;
      else row.untranslated.push(lang + ': ' + t);
    }
  }
  row.rendered = Math.max(0, ...targets.map((l) => row.total[l]));
  const enCells = new Map(Array.isArray(en[s.id + '__cells']) ? en[s.id + '__cells'] : []);
  for (const lang of targets) {
    const raw = (results[lang] || {})[s.id + '__cells'];
    const cells = new Map(Array.isArray(raw) ? raw : []);
    for (const [cell, text] of enCells) {
      if (!text) continue;
      if (cells.has(cell) && !cells.get(cell)) {
        row.blank[lang]++;
        row.blankKeys.push(lang + '  ' + s.id + '  ' + cell.split('#')[0] + '  blank where English shows ' + JSON.stringify(text.slice(0, 60)));
      }
    }
  }
  rows.push(row);
}

if (asJson) { console.log(JSON.stringify({ rows, en, results }, null, 2)); process.exit(0); }
const cell = (v) => String(v).padStart(12);
console.log('screen'.padEnd(24) + 'allowed'.padStart(9) + targets.map((l) => l.padStart(12)).join('') + '  left in English');
const tot = { allowed: 0, left: 0, total: {} };
for (const r of targets) { tot[r] = 0; tot.total[r] = 0; }
for (const row of rows) {
  tot.allowed += row.allowed; tot.left += row.untranslated.length;
  for (const l of targets) { tot[l] += row[l] || 0; tot.total[l] += row.total[l] || 0; }
  console.log(row.screen.padEnd(24) + String(row.allowed).padStart(9) + targets.map((l) => cell((row[l] || 0) + '/' + row.total[l])).join('') + '  ' + row.untranslated.length + (row.error ? '  ERROR ' + row.error : ''));
}
console.log('TOTAL'.padEnd(24) + String(tot.allowed).padStart(9) + targets.map((l) => cell(tot[l] + '/' + tot.total[l])).join('') + '  ' + tot.left);
const sample = rows.flatMap((r) => r.untranslated).slice(0, 40);
if (sample.length) { console.log('\nleft in English (sample):'); for (const t of sample) console.log('  ' + t.slice(0, 100)); }

const blanks = rows.flatMap((r) => r.blankKeys);
console.log('\nblank where a sentence belongs: ' + blanks.length);
for (const b of blanks.slice(0, 40)) console.log('  ' + b);

// An offered language must render at least what it claims. Offered languages claim their coverage
// in languages.json; a language whose rendered translated count falls below that share of the
// screen strings, or whose run produced no data, fails the gate whether or not a blank shows.
const registry = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
const shortfalls = [];
for (const lang of targets) {
  const rec = registry.find((l) => l.code === lang);
  const claim = rec && rec.offered ? (rec.claim || 0) : 0;
  if (!claim) continue;
  const need = Math.ceil((tot.total[lang] * claim) / 100);
  if ((results[lang] || {}).error || tot[lang] < need) shortfalls.push(`${lang}: renders ${tot[lang]}/${tot.total[lang]}, claims ${claim}% (needs ${need})${(results[lang] || {}).error ? ' [' + results[lang].error + ']' : ''}`);
}
if (shortfalls.length) { console.log('\nbelow claim:'); for (const x of shortfalls) console.log('  ' + x); }
const failed = blanks.length > 0 || shortfalls.length > 0 || (strict && tot.left > 0);
if (failed) {
  console.log('\nFAIL: ' + (shortfalls.length ? shortfalls.length + ' language(s) below their claim' + (blanks.length || (strict && tot.left) ? ', ' : '') : '') + (blanks.length ? blanks.length + ' blank(s) where the English screen has a sentence' : '') +
    (blanks.length && strict && tot.left ? ', ' : '') +
    (strict && tot.left ? tot.left + ' string(s) left in English' : ''));
}
process.exit(failed ? 1 : 0);
