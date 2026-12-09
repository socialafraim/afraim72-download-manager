// Source-drift gate: a hash of the English text each translation was made from.
//
// A translation can be complete and stale at the same time. If the English is rewritten and the
// locale is not, the old sentence stays, differs from the current English, and every count that
// asks "is it different from English?" calls it translated.
//
// Each locale keeps locales/<code>.source.json: {key: sha256(English at translation time)}.
// The gate separates two faults that need different fixes:
//   stale        the English moved and this value was not retranslated
//   untranslated the English never moved, so this value was never a translation of it
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const LOCALES = path.join(I18N, 'locales');
const args = process.argv.slice(2);
const seed = args.includes('--seed');
const only = (args.find((a) => a.startsWith('--lang=')) || '').split('=')[1];

const en = JSON.parse(fs.readFileSync(path.join(LOCALES, 'en.json'), 'utf8'));
const languages = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
export const hash = (s) => crypto.createHash('sha256').update(String(s)).digest('hex').slice(0, 16);

export function sourceMap(code) {
  const file = path.join(LOCALES, code + '.source.json');
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : null;
}

export function staleKeys(code, loc) {
  const src = sourceMap(code);
  if (!src) return null;
  const out = [];
  for (const [k, v] of Object.entries(loc)) {
    if (typeof v !== 'string' || typeof en[k] !== 'string') continue;
    if (k.startsWith('_')) continue;
    if (!(k in src) || src[k] !== hash(en[k])) out.push(k);
  }
  return out;
}

function main() {
  const targets = languages.filter((l) => l.code !== 'en' && l.offered !== false && (!only || l.code === only));
  if (seed) {
    let n = 0;
    for (const l of targets) {
      const loc = JSON.parse(fs.readFileSync(path.join(LOCALES, l.code + '.json'), 'utf8'));
      const out = {};
      out._seeded_at = new Date().toISOString();
      out._note = 'sha256 (first 16 hex) of the English value this locale was translated from, taken at _seeded_at. A mismatch means the English moved and this value was not retranslated.';
      for (const k of Object.keys(loc)) if (typeof en[k] === 'string') out[k] = hash(en[k]);
      fs.writeFileSync(path.join(LOCALES, l.code + '.source.json'), JSON.stringify(out, null, 2) + '\n');
      n += Object.keys(out).length;
    }
    console.log(`seeded source hashes for ${targets.length} locale(s), ${n} key(s)`);
    return;
  }
  let total = 0;
  for (const l of targets) {
    const loc = JSON.parse(fs.readFileSync(path.join(LOCALES, l.code + '.json'), 'utf8'));
    const keys = staleKeys(l.code, loc);
    if (keys === null) { console.log(`${l.code}: no source snapshot`); total++; continue; }
    total += keys.length;
    console.log(`${l.code}: ${keys.length} stale`);
    for (const k of keys.slice(0, 5)) console.log(`  ${l.code}: ${k} - the English moved, this value did not`);
  }
  console.log(`\n${total} stale key(s)`);
  process.exit(total ? 1 : 0);
}

if (process.argv[1] && process.argv[1].endsWith('source.mjs')) main();
