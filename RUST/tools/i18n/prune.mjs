// Drops keys no source references any more, from en.json and from every locale.
//   node prune.mjs [--dry]
'use strict';

import fs from 'node:fs';
import path from 'node:path';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const LOCALES = path.join(I18N, 'locales');
const dry = process.argv.includes('--dry');

const used = new Set();
for (const f of ['index.html', 'wiring.js', 'bridge-real.js', 'desktop.js']) {
  const text = fs.readFileSync(path.join(WEB, f), 'utf8');
  for (const m of text.matchAll(/data-i18n(?:-html)?="([^"]+)"/g)) used.add(m[1]);
  for (const m of text.matchAll(/data-i18n-attr="([^"]*)"/g)) for (const p of m[1].split(';')) { const i = p.indexOf(':'); if (i > 0) used.add(p.slice(i + 1).trim()); }
  for (const m of text.matchAll(/\bT\(\s*"([^"]+)"/g)) used.add(m[1]);
}

const en = JSON.parse(fs.readFileSync(path.join(LOCALES, 'en.json'), 'utf8'));
const dead = Object.keys(en).filter((k) => !used.has(k));
console.log(`dead keys in en.json: ${dead.length}`);
for (const k of dead) console.log('  ', k, '=>', JSON.stringify(en[k].slice(0, 60)));
if (!dry && dead.length) {
  const keep = {};
  for (const [k, v] of Object.entries(en)) if (used.has(k)) keep[k] = v;
  fs.writeFileSync(path.join(LOCALES, 'en.json'), JSON.stringify(Object.fromEntries(Object.keys(keep).sort().map((k) => [k, keep[k]])), null, 2) + '\n');
}

let dropped = 0;
for (const file of fs.readdirSync(LOCALES)) {
  if (!file.endsWith('.json') || file === 'en.json') continue;
  const p = path.join(LOCALES, file);
  const obj = JSON.parse(fs.readFileSync(p, 'utf8'));
  const keep = {};
  for (const [k, v] of Object.entries(obj)) {
    if (used.has(k)) keep[k] = v;
    else dropped++;
  }
  if (!dry && dropped) fs.writeFileSync(p, JSON.stringify(Object.fromEntries(Object.keys(keep).sort().map((k) => [k, keep[k]])), null, 2) + '\n');
}
console.log(`unused keys dropped from locales: ${dropped}${dry ? ' (dry run)' : ''}`);
