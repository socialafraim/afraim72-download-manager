// Coverage per screen, not per first paint.
//   node screens.mjs [--json]
// A screen is one settings page or one dialog in the markup, plus the main tabbed area.
// Strings a renderer builds in JavaScript are counted in their own bucket, because nothing
// in the markup says which screen they land on; that bucket is reported, not folded in.
'use strict';
import fs from 'node:fs';
import path from 'node:path';
import { isDNT } from './dnt.mjs';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const html = fs.readFileSync(path.join(WEB, 'index.html'), 'utf8');
const rd = (p) => JSON.parse(fs.readFileSync(p, 'utf8'));
const en = rd(path.join(I18N, 'locales/en.json'));
const languages = rd(path.join(I18N, 'languages.json'));

function span(start) {
  let depth = 0;
  const re = /<div\b|<\/div>/g;
  re.lastIndex = start;
  let m;
  while ((m = re.exec(html))) {
    if (m[0] === '</div>') { depth--; if (depth === 0) return [start, m.index + 6]; }
    else depth++;
  }
  return [start, html.length];
}
const keysIn = (text) => {
  const out = new Set();
  for (const m of text.matchAll(/data-i18n(?:-html)?="([^"]+)"/g)) out.add(m[1]);
  for (const m of text.matchAll(/data-i18n-attr="([^"]*)"/g)) {
    for (const pair of m[1].split(';')) { const i = pair.indexOf(':'); if (i > 0) out.add(pair.slice(i + 1).trim()); }
  }
  return out;
};

const screens = [];
for (const m of html.matchAll(/<div class="setpage[^"]*" data-setpage="([\w-]+)"/g)) {
  const [a, b] = span(m.index);
  screens.push({ id: 'settings:' + m[1], keys: keysIn(html.slice(a, b)) });
}
for (const m of html.matchAll(/<div class="dialog[^"]*" id="(dlg-[\w-]+)"/g)) {
  if (m[1] === 'dlg-settings') continue; // it holds the ten settings pages, counted above
  const [a, b] = span(m.index);
  screens.push({ id: m[1], keys: keysIn(html.slice(a, b)) });
}
const inMarkup = new Set();
for (const s of screens) for (const k of s.keys) inMarkup.add(k);
screens.push({ id: 'main', keys: new Set([...keysIn(html)].filter((k) => !inMarkup.has(k))) });

// strings built by renderers
const jsKeys = new Set();
{
  // the inline script in index.html carries keys too; leaving it out is what made keys
  // look unattributed when they were used all along
  const text = html.slice(html.indexOf('<script>', html.indexOf('<body')));
  for (const m of text.matchAll(/\bT\(\s*"([^"]+)"/g)) jsKeys.add(m[1]);
  for (const m of text.matchAll(/"t\.[a-z0-9-]+"/g)) jsKeys.add(m[0].slice(1, -1));
}
for (const f of ['wiring.js', 'bridge-real.js', 'desktop.js']) {
  const text = fs.readFileSync(path.join(WEB, f), 'utf8');
  for (const m of text.matchAll(/\bT\(\s*"([^"]+)"/g)) jsKeys.add(m[1]);
  for (const m of text.matchAll(/"t\.[a-z0-9-]+"/g)) jsKeys.add(m[0].slice(1, -1));
}
const inScreens = new Set();
for (const s of screens) for (const k of s.keys) inScreens.add(k);
const rendererKeys = [...jsKeys].filter((k) => !inScreens.has(k));

const keep = (k) => { const t = en[k]; if (t === undefined) return true; return !isDNT(k, t); };
const langs = languages.map((l) => l.code).filter((c) => c !== 'en');
const values = {};
for (const c of langs) {
  let loc = {}, same = new Set();
  try { loc = rd(path.join(I18N, 'locales', c + '.json')); } catch (e) { loc = {}; }
  try { same = new Set(rd(path.join(I18N, 'locales', c + '.same.json'))); } catch (e) { same = new Set(); }
  values[c] = { loc, same };
}
const done = (c, k) => { const v = values[c].loc[k]; return typeof v === 'string' && v !== '' && (v !== en[k] || values[c].same.has(k)); };

const rows = screens.map((s) => {
  const keys = [...s.keys].filter(keep);
  const row = { screen: s.id, strings: keys.length, notInCatalog: keys.filter((k) => en[k] === undefined).length, coverage: {} };
  for (const c of langs) row.coverage[c] = keys.filter((k) => done(c, k)).length;
  return row;
});
const rk = rendererKeys.filter(keep);
const renderer = { screen: 'renderer strings (no screen in markup)', strings: rk.length, notInCatalog: rk.filter((k) => en[k] === undefined).length, coverage: {} };
for (const c of langs) renderer.coverage[c] = rk.filter((k) => done(c, k)).length;

if (process.argv.includes('--orphans')) {
  const attributed = new Set([...inScreens, ...jsKeys]);
  const orphans = Object.keys(en).filter((k) => !isDNT(k, en[k]) && !attributed.has(k));
  console.log('translatable ' + Object.keys(en).filter((k) => !isDNT(k, en[k])).length + ', unattributed ' + orphans.length);
  for (const k of orphans) console.log(k + ' | ' + String(en[k]).slice(0, 100));
  process.exit(0);
}
const json = process.argv.includes('--json');
if (json) { console.log(JSON.stringify({ rows, renderer }, null, 2)); process.exit(0); }
const show = ['ar', 'fr'];
const cell = (v) => String(v).padStart(10);
console.log('screen'.padEnd(28) + 'strings'.padStart(8) + show.map((c) => c.padStart(10)).join(''));
for (const r of rows.concat([renderer])) {
  console.log(r.screen.padEnd(28) + String(r.strings).padStart(8) + show.map((c) => cell(r.coverage[c] + '/' + r.strings)).join('') + (r.notInCatalog ? '  not in catalog: ' + r.notInCatalog : ''));
}
const total = rows.reduce((a, r) => a + r.strings, 0);
console.log('screens'.padEnd(28) + String(total).padStart(8) + show.map((c) => cell(rows.reduce((a, r) => a + r.coverage[c], 0) + '/' + total)).join(''));
console.log('screens measured: ' + rows.length + ', renderer strings separate: ' + renderer.strings);
