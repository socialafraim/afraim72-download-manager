// One-shot migration: the kit shipped with a handful of Arabic strings hard-coded in the
// JS. They are catalog keys now, so the English source has to be English and the Arabic
// has to live in ar.json. This rewrites those keys in the sources and splits the pair.
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { slug } from './keys.mjs';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const fixes = JSON.parse(fs.readFileSync(path.join(I18N, 'source-fixes.json'), 'utf8'));
const enPath = path.join(I18N, 'locales', 'en.json');
const en = JSON.parse(fs.readFileSync(enPath, 'utf8'));

const oldKeys = Object.keys(fixes);
for (const k of oldKeys) {
  if (!(k in en)) console.warn('fix key not in catalog:', k);
}
const keep = new Set(Object.keys(en).filter((k) => !oldKeys.includes(k)));
const enToKey = new Map();
for (const k of keep) enToKey.set(en[k], k);

const rename = new Map();
const arAdd = {};
const used = new Set(keep);
for (const [oldKey, fix] of Object.entries(fixes)) {
  let key = enToKey.get(fix.en);
  if (!key) {
    const base = 't.' + slug(fix.en);
    key = base;
    let n = 1;
    while (used.has(key)) { n++; key = base + '-' + n; }
    used.add(key);
    enToKey.set(fix.en, key);
    en[key] = fix.en;
  }
  rename.set(oldKey, key);
  arAdd[key] = fix.ar;
}

// rewrite the key in every source file
const files = ['index.html', 'wiring.js', 'bridge-real.js', 'desktop.js'];
let replaced = 0;
for (const f of files) {
  const p = path.join(WEB, f);
  let text = fs.readFileSync(p, 'utf8');
  for (const [oldKey, newKey] of rename) {
    if (oldKey === newKey) continue;
    const parts = text.split('"' + oldKey + '"');
    replaced += parts.length - 1;
    text = parts.join('"' + newKey + '"');
  }
  fs.writeFileSync(p, text);
}

for (const k of oldKeys) delete en[k];
const sorted = Object.fromEntries(Object.keys(en).sort().map((k) => [k, en[k]]));
fs.writeFileSync(enPath, JSON.stringify(sorted, null, 2) + '\n');

const arPath = path.join(I18N, 'locales', 'ar.json');
const ar = fs.existsSync(arPath) ? JSON.parse(fs.readFileSync(arPath, 'utf8')) : {};
for (const [k, v] of Object.entries(arAdd)) ar[k] = v;
fs.writeFileSync(arPath, JSON.stringify(Object.fromEntries(Object.keys(ar).sort().map((k) => [k, ar[k]])), null, 2) + '\n');

const stillAr = Object.entries(sorted).filter(([, v]) => /[\u0600-\u06ff]/.test(v));
console.log(`renamed ${rename.size} keys, ${replaced} source occurrences, ${Object.keys(sorted).length} keys left`);
console.log('arabic left in the english source:', stillAr.length);
for (const [k, v] of stillAr.slice(0, 10)) console.log('  ', k, '=>', JSON.stringify(v.slice(0, 80)));
