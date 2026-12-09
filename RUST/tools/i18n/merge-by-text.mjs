// Merges a language's translated chunk files into its locale file by matching the
// English text each chunk entry carries, not by array position.
//
// Why: chunk indices come from a snapshot of the translatable list, and that list
// changes whenever a key is reclassified as data (dnt.json). Position-based merging
// would then slide a translation onto its neighbour's key. Matching on the English
// text keeps a translation attached to the string it actually translates.
//
//   node merge-by-text.mjs <code>
'use strict';

import fs from 'node:fs';
import path from 'node:path';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const LOCALES = path.join(I18N, 'locales');
const TRANS = path.join(I18N, 'translate');
const code = process.argv[2];
if (!code) {
  console.error('usage: node merge-by-text.mjs <code>');
  process.exit(2);
}

const en = JSON.parse(fs.readFileSync(path.join(LOCALES, 'en.json'), 'utf8'));
const files = fs.readdirSync(TRANS);

const englishAt = new Map();
for (const f of files.filter((f) => /^en-\d+\.json$/.test(f))) {
  const chunk = JSON.parse(fs.readFileSync(path.join(TRANS, f), 'utf8'));
  for (const [i, text] of Object.entries(chunk)) englishAt.set(String(i), text);
}

const keysFor = new Map();
for (const [k, text] of Object.entries(en)) {
  if (!keysFor.has(text)) keysFor.set(text, []);
  keysFor.get(text).push(k);
}

const out = {};
let mapped = 0;
let unknown = 0;
const used = new Set();
for (const f of files.filter((f) => f.startsWith(code + '-') && f.endsWith('.json')).sort()) {
  const chunk = JSON.parse(fs.readFileSync(path.join(TRANS, f), 'utf8'));
  for (const [i, value] of Object.entries(chunk)) {
    const english = englishAt.get(String(i));
    const candidates = english ? keysFor.get(english) : null;
    if (!candidates || !candidates.length) { unknown++; continue; }
    const key = candidates.find((k) => !used.has(k)) || candidates[0];
    used.add(key);
    out[key] = value;
    mapped++;
  }
}

let filled = 0;
for (const k of Object.keys(en)) if (!(k in out)) { out[k] = en[k]; filled++; }

const ordered = {};
for (const k of Object.keys(en)) if (k in out) ordered[k] = out[k];
fs.writeFileSync(path.join(LOCALES, code + '.json'), JSON.stringify(ordered, null, 1) + '\n');
console.log(`${code}: ${mapped} translated entries mapped by English text, ${filled} keys filled with English, ${unknown} entries had no matching source string`);
