// Builds the i18n catalog from the web kit sources.
//   node extract.mjs           rewrite the sources in place and write en.json + catalog.json
//   node extract.mjs --check   exit 1 if any user-visible string is still hard-coded
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { collectSites, sitesToEdits, applyEdits } from './rewrite-html.mjs';
import { assignKeys } from './keys.mjs';
import { extractJsSites } from './rewrite-js.mjs';

import { WEB, LOCALES, CATALOG } from './paths.mjs';
const INDEX = path.join(WEB, 'index.html');
const JS_FILES = ['i18n.js', 'wiring.js', 'bridge-real.js', 'desktop.js'];

const check = process.argv.includes('--check');
const lineOf = (text, offset) => text.slice(0, offset).split('\n').length;

const html = fs.readFileSync(INDEX, 'utf8');
const bodyStart = html.indexOf('<body');
const inlineStart = html.indexOf('<script>', bodyStart);

const { sites } = collectSites(html);
const titleMatch = html.match(/<title>([^<]*)<\/title>/);
const titleSite = titleMatch && /\p{L}/u.test(titleMatch[1]) ? { en: titleMatch[1].trim(), index: titleMatch.index } : null;

const sources = [{ file: 'index.html', text: html.slice(inlineStart), base: inlineStart, lineBase: lineOf(html, inlineStart), js: true }];
for (const f of JS_FILES) sources.push({ file: f, text: fs.readFileSync(path.join(WEB, f), 'utf8'), base: 0, lineBase: 1, js: true });
for (const src of sources) src.sites = extractJsSites(src.text, src.file, src.lineBase);

const jsSites = sources.flatMap((s) => s.sites);
const total = sites.length + (titleSite ? 1 : 0) + jsSites.length;

if (check) {
  if (total) {
    console.error(`hard-coded user-visible strings: ${total}`);
    for (const s of sites.slice(0, 8)) console.error('  markup', s.kind, JSON.stringify(s.en.slice(0, 70)));
    if (titleSite) console.error('  <title>', JSON.stringify(titleSite.en));
    for (const s of jsSites.slice(0, 8)) console.error('  js', s.file + ':' + s.line, JSON.stringify(s.en.slice(0, 70)));
    process.exit(1);
  }
  console.log('i18n: no hard-coded user-visible strings');
  process.exit(0);
}

// ---- keys
const order = [];
const push = (t) => { if (t && !order.includes(t)) order.push(t); };
if (titleSite) push(titleSite.en);
for (const s of sites) {
  if (s.kind === 'attr') s.attrs.forEach((a) => push(a.en));
  else push(s.en);
}
for (const s of jsSites) s.texts.forEach((t) => push(t.en));
const keyMap = assignKeys(order);
const keyOf = (t) => keyMap.get(t);

// ---- edits on index.html (all in original coordinates, applied in one pass)
const edits = [];
if (titleSite) {
  edits.push({
    start: titleSite.index,
    end: titleSite.index + titleMatch[0].length,
    text: `<title data-i18n="${keyOf(titleSite.en)}"></title>`,
  });
}
edits.push(...sitesToEdits(sites, keyOf));
const inlineBase = sources[0].base;
for (const s of sources[0].sites) {
  edits.push({ start: inlineBase + s.start, end: inlineBase + s.end, text: s.replacement(keyOf) });
}
for (const e of edits) {
  if (!Number.isFinite(e.start ?? e.at) || !Number.isFinite(e.end ?? e.at)) {
    throw new Error('bad edit offsets: ' + JSON.stringify(e).slice(0, 200));
  }
}
const skippedEdits = [];
fs.writeFileSync(INDEX, applyEdits(html, edits, skippedEdits));
if (skippedEdits.length) {
  console.error(`skipped ${skippedEdits.length} overlapping edits`);
  for (const e of skippedEdits.slice(0, 6)) {
    const at = e.at ?? e.start;
    console.error('  at line', lineOf(html, at), JSON.stringify(html.slice(Math.max(0, at - 50), at + 50)));
  }
}

// ---- edits on the external scripts
for (const src of sources.slice(1)) {
  if (!src.sites.length) continue;
  const out = applyEdits(src.text, src.sites.map((s) => ({ start: s.start, end: s.end, text: s.replacement(keyOf) })));
  fs.writeFileSync(path.join(WEB, src.file), out);
}

// ---- catalog files
fs.mkdirSync(LOCALES, { recursive: true });
const en = {};
const catalog = {};
const add = (text, meta) => {
  const k = keyOf(text);
  if (!k) return;
  en[k] = text;
  catalog[k] = catalog[k] || { en: text, sites: [] };
  if (meta.html) catalog[k].html = true;
  if (meta.frag) catalog[k].frag = true;
  catalog[k].sites.push({ file: meta.file, line: meta.line, kind: meta.kind });
};
if (titleSite) add(titleSite.en, { file: 'RUST/web/index.html', line: lineOf(html, titleSite.index), kind: 'title' });
for (const s of sites) {
  const line = lineOf(html, s.start);
  if (s.kind === 'attr') s.attrs.forEach((a) => add(a.en, { file: 'RUST/web/index.html', line, kind: 'attr:' + a.name }));
  else add(s.en, { file: 'RUST/web/index.html', line, kind: s.kind, html: s.kind === 'html' });
}
for (const s of jsSites) {
  for (const t of s.texts) add(t.en, { file: 'RUST/web/' + s.file, line: s.line, kind: s.kind, html: t.html, frag: t.frag });
}
const sorted = (o) => Object.fromEntries(Object.keys(o).sort().map((k) => [k, o[k]]));
// This tool rebuilds the catalog from a scan of the page, so a scan that finds less than the
// catalog already holds is not a cleanup: it is a page that has already been wrapped, and writing
// it would delete every key the page no longer spells out (once: all 1289 of them, in one run of
// this file without --check). A write that loses keys therefore needs --force and says what it
// would lose.
// --force is not a wider version of the same cleanup, and this scan cannot know what it drops: it
// reads the page, and the page has never held the native interface's strings. The fourteen day
// chips (day.0..day.6, daylong.0..daylong.6), the ten counted forms (t.peers.one/.other and the
// four other bases), and every native-shell key go with a forced shrink. Those keys are on r10
// today because this guard refused to write a smaller catalog, so a run that means to lose keys
// has to name them before it passes --force: an unexamined --force takes the catalogue's native
// half with it.
const EN_FILE = path.join(LOCALES, 'en.json');
const before = fs.existsSync(EN_FILE) ? Object.keys(JSON.parse(fs.readFileSync(EN_FILE, 'utf8'))).length : 0;
const after = Object.keys(en).length;
const force = process.argv.includes('--force');
if (after < before && !force) {
  console.error(`i18n: the scan found ${after} key(s) and the catalog holds ${before}; refusing to overwrite (${sites.length} markup site(s), ${jsSites.length} js site(s) scanned). The page is already wrapped: use extract.mjs --check to prove nothing is left hard-coded, or --force if the shrink is intended.`);
  process.exit(2);
}
fs.writeFileSync(EN_FILE, JSON.stringify(sorted(en), null, 2) + '\n');
fs.writeFileSync(CATALOG, JSON.stringify(sorted(catalog), null, 2) + '\n');
console.log(`i18n: ${after} keys from ${sites.length} markup sites and ${jsSites.length} js sites`);
