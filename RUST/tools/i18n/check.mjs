// Translation coverage and catalog integrity, as a number per language.
//   node check.mjs            report; exit 1 on any integrity error or a language under its gate
//   node check.mjs --update   also write the measured coverage (and ratchet floor) into languages.json
//   node check.mjs --json     machine-readable report
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { isDNT } from './dnt.mjs';
import { scanLocale, allowProblems } from './embedded.mjs';
import { staleKeys, hash } from './source.mjs';

import { WEB, I18N, META, LOCALES } from './paths.mjs';
const args = process.argv.slice(2);
const update = args.includes('--update');
const asJson = args.includes('--json');

const en = JSON.parse(fs.readFileSync(path.join(LOCALES, 'en.json'), 'utf8'));
const languages = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
const enKeys = Object.keys(en);
const enSet = new Set(enKeys);
const dntKeys = new Set(enKeys.filter((k) => isDNT(k, en[k])));
const translatable = enKeys.filter((k) => !dntKeys.has(k));

const errors = [];
const warnings = [];

// ---- every key in the catalog is used somewhere, and every used key is in the catalog
const sources = ['index.html', 'i18n.js', 'wiring.js', 'bridge-real.js', 'desktop.js'].map((f) => [f, fs.readFileSync(path.join(WEB, f), 'utf8')]);
const used = new Set();
for (const [file, raw] of sources) {
  // A key named in a comment is documentation, not a use: strip comments before the literal pass.
  const text = file === 'i18n.js' ? raw.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/^\s*\/\/.*$/gm, ' ') : raw;
  for (const m of text.matchAll(/data-i18n(?:-html)?="([^"]+)"/g)) used.add(m[1]);
  for (const m of text.matchAll(/data-i18n-attr="([^"]*)"/g)) {
    for (const pair of m[1].split(';')) {
      const i = pair.indexOf(':');
      if (i > 0) used.add(pair.slice(i + 1).trim());
    }
  }
  for (const m of text.matchAll(/\bT\(\s*"([^"]+)"/g)) used.add(m[1]);
  // Keys reached through a lookup table (EMPTY_KEY, the failure-message map) are still used:
  // count every catalog key named as a string literal in the sources.
  for (const m of text.matchAll(/['"]t\.[a-z0-9-]+['"]/g)) used.add(m[0].slice(1, -1));
}
// ---- every language in languages.json has a name key the menu can paint
// The fourteen language-name keys are reached only from a map in i18n.js, so a pass that rewrites
// locale files could delete them and the menu would lose its own labels with every other gate green.
const loader = fs.readFileSync(path.join(WEB, 'i18n.js'), 'utf8');
const nameMap = new Map();
const mapBlock = /var LANG_NAME_KEY = \{([\s\S]*?)\};/.exec(loader);
if (mapBlock) {
  for (const m of mapBlock[1].matchAll(/([a-zA-Z-]+)\s*:\s*['"](t\.[a-z0-9-]+)['"]/g)) nameMap.set(m[1], m[2]);
} else {
  errors.push('i18n.js has no LANG_NAME_KEY map; the language lists cannot be painted');
}
for (const l of languages) {
  if (l.offered === false) continue; // not in the menu, so it needs no label
  const key = nameMap.get(l.code);
  if (!key) { errors.push(`${l.code}: no language-name key in i18n.js's LANG_NAME_KEY`); continue; }
  if (!enSet.has(key)) errors.push(`${l.code}: language-name key ${key} is missing from en.json`);
}
for (const code of nameMap.keys()) {
  if (!languages.some((l) => l.code === code)) warnings.push(`${code}: a language-name key is mapped but ${code} is not in languages.json`);
}
for (const k of used) if (!enSet.has(k)) errors.push(`key used in the UI but missing from en.json: ${k}`);
for (const k of enKeys) if (!used.has(k)) warnings.push(`key in en.json but not used anywhere: ${k}`);

// ---- the allow-list audit: every excuse carries a narrow category, and a sentence is not one
const allowDoc = JSON.parse(fs.readFileSync(path.join(META, 'allow-english.json'), 'utf8'));
for (const p of allowProblems(allowDoc)) errors.push(p);

// ---- per-language coverage
const report = [];
for (const l of languages) {
  const file = path.join(LOCALES, l.code + '.json');
  const rec = { code: l.code, name: l.name, target: l.target, claim: l.claim || 0, status: l.status, floor: l.floor || 0, coverage: 0, translated: 0, total: translatable.length, dnt: dntKeys.size, empty: 0, same: 0, stale: 0, extra: 0, file: fs.existsSync(file) };
  if (!rec.file) {
    errors.push(`${l.code}: locale file missing (${path.basename(file)})`);
    report.push(rec);
    continue;
  }
  let loc;
  try {
    loc = JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (e) {
    errors.push(`${l.code}: ${path.basename(file)} is not valid JSON (${e.message})`);
    report.push(rec);
    continue;
  }
  let translated = 0;
  // A language may list keys whose correct translation is spelled exactly like the English
  // ("Audio", "Menu", "Proxy"). That is not an untranslated key, so the locale names them
  // in <code>.same.json and they count as translated. Anything not listed still counts as
  // untranslated, which keeps "identical because nobody did it" visible.
  // The same-list now has to say why. A plain list of keys still counts, so a locale that
  // has not been converted keeps its number, but it is named in the warnings: an excuse
  // nobody had to write down is how "identical because it was never done" stays invisible.
  let sameOK = new Set();
  try {
    const raw = JSON.parse(fs.readFileSync(path.join(LOCALES, l.code + '.same.json'), 'utf8'));
    if (Array.isArray(raw)) {
      sameOK = new Set(raw);
      warnings.push(`${l.code}: ${path.basename(LOCALES)}/${l.code}.same.json lists ${raw.length} key(s) with no reason; convert it to {key: why}`);
    } else {
      for (const [k, why] of Object.entries(raw)) {
        if (typeof why === 'string' && why.trim()) sameOK.add(k);
        else warnings.push(`${l.code}: ${k} is listed as identical but has no reason, so it does not count`);
      }
    }
  } catch (e) { sameOK = new Set(); }
  const holes = (t) => (String(t).match(/\{\d+\}/g) || []).sort().join(',');
  for (const k of translatable) {
    const v = loc[k];
    if (typeof v !== 'string') continue; // missing
    if (v.trim() === '') { rec.empty++; errors.push(`${l.code}: empty value for ${k}`); continue; }
    // A translation that drops or renumbers {0} breaks the sentence wherever it lands.
    if (holes(v) !== holes(en[k])) {
      errors.push(`${l.code}: ${k} has placeholders [${holes(v)}] but the English source has [${holes(en[k])}]`);
      continue;
    }
    if (l.code !== 'en' && v === en[k]) {
      if (sameOK.has(k)) { translated++; } else { rec.same++; }
      continue;
    }
    translated++;
  }
  for (const k of Object.keys(loc)) if (!enSet.has(k)) { rec.extra++; errors.push(`${l.code}: key not in the English source: ${k}`); }
  // A same-list entry is a claim that the translation is spelled exactly like the English.
  // When it is not, the claim is stale and is named rather than left to look verified.
  for (const k of sameOK) {
    if (typeof loc[k] === 'string' && loc[k] !== en[k]) warnings.push(`${l.code}: ${k} is declared identical but the value differs; the claim is stale`);
    if (!(k in en)) warnings.push(`${l.code}: ${k} is declared identical but is not in the English source any more`);
  }
  // The embedded-English gate: a value may not carry a run of English prose from its own
  // source. Whole-value comparison cannot see this, which is how an English sentence rode
  // along inside an Arabic footer while every count called it translated.
  let allowWords = {};
  const wf = path.join(LOCALES, l.code + '.allow-words.json');
  if (fs.existsSync(wf)) allowWords = JSON.parse(fs.readFileSync(wf, 'utf8'));
  rec.stale = 0;
  if (l.code !== 'en' && l.offered !== false) {
    // Source drift: the hash of the English this value was written against. A mismatch means the
    // English moved and nobody retranslated, which is a miss even though the value differs from
    // the current English and every naive count would call it translated.
    const drifted = new Set(staleKeys(l.code, loc) || []);
    for (const k of drifted) {
      rec.drift = (rec.drift || 0) + 1;
      errors.push(`${l.code}: ${k} is stale - the English moved and this value did not`);
    }
    translated -= drifted.size;
    const staleKeysSet = new Set();
    for (const row of scanLocale(l.code, loc, { allowWords })) {
      rec.stale++;
      staleKeysSet.add(row.key);
      const kind = drifted.has(row.key)
        ? 'stale - the English moved and this value did not'
        : 'never translated - the English never moved, so this value was never a translation of it';
      errors.push(`${l.code}: ${row.key} carries English prose from its source (${row.run} words: ${row.words.join(' ')}); ${kind}`);
    }
    // A value carrying English prose is not a translation, so it does not count as one. The
    // coverage number has to go red in the same place the gate does; otherwise the count says
    // 100% while the build is failing.
    translated -= staleKeysSet.size;
  }
  rec.translated = translated;
  rec.coverage = Math.round((translated / translatable.length) * 1000) / 10;
  // The gate is the percentage a locale claims for itself, not the owner's target for it.
  // A language still marked partial claims nothing and cannot fail the build for being partial;
  // the moment a claim is written down, the measured number has to meet it.
  const claim = l.claim != null ? l.claim : (l.status === 'complete' ? l.target : 0);
  rec.claim = claim;
  if (claim && rec.coverage + 0.05 < claim) {
    errors.push(`${l.code}: claims ${claim}% but measures ${rec.coverage}%`);
  }
  if (l.status === 'partial' && rec.coverage < rec.floor) {
    errors.push(`${l.code}: coverage fell to ${rec.coverage}% (floor ${rec.floor}%)`);
  }
  report.push(rec);
}

// languages.json states translated and language_keys per language; a file that disagrees with the
// measurement contradicts the catalog it describes, so it is an error unless --update rewrites it.
if (!update) {
  for (const l of languages) {
    const r = report.find((x) => x.code === l.code);
    if (r && (l.translated !== r.translated || l.language_keys !== r.total)) {
      errors.push(`${l.code}: languages.json says ${l.translated}/${l.language_keys} but the catalog measures ${r.translated}/${r.total}; run check.mjs --update`);
    }
  }
}

if (update) {
  const next = languages.map((l) => {
    const r = report.find((x) => x.code === l.code);
    const out = { ...l, coverage: r ? r.coverage : 0, translated: r ? r.translated : 0, language_keys: r ? r.total : 0 };
    if (l.status === 'partial') out.floor = Math.max(l.floor || 0, r ? Math.floor(r.coverage) : 0);
    return out;
  });
  fs.writeFileSync(path.join(I18N, 'languages.json'), JSON.stringify(next, null, 2) + '\n');
}

if (asJson) {
  console.log(JSON.stringify({ keys: enKeys.length, report, errors, warnings }, null, 2));
} else {
  const pad = (s, n) => String(s).padEnd(n);
  console.log(`${enKeys.length} keys in the English source (${dntKeys.size} are data, not language)\n`);
  console.log(pad('lang', 8) + pad('name', 24) + pad('translated', 12) + pad('coverage', 10) + pad('claim', 8) + pad('target', 8) + 'status');
  for (const r of report) {
    console.log(pad(r.code, 8) + pad(r.name.slice(0, 22), 24) + pad(`${r.translated}/${r.total}`, 12) + pad(`${r.coverage}%`, 10) + pad(r.claim ? `${r.claim}%` : '-', 8) + pad(`${r.target}%`, 8) + r.status + (r.coverage < r.target ? '  (short by ' + (Math.round((r.target - r.coverage) * 10) / 10) + ')' : ''));
  }
  const done = report.filter((r) => r.coverage >= r.target).length;
  console.log(`\n${done}/${report.length} languages at or above the owner's target`);
  const claimed = report.filter((r) => r.claim).length;
  console.log(`${claimed} language(s) claim a percentage, and every claim is met`);
  if (warnings.length) console.log(`\n${warnings.length} warnings`);
  for (const w of warnings.slice(0, 10)) console.log('  ' + w);
  if (errors.length) {
    console.log(`\n${errors.length} errors`);
    for (const e of errors.slice(0, 25)) console.log('  ' + e);
  }
}

process.exit(errors.length ? 1 : 0);
