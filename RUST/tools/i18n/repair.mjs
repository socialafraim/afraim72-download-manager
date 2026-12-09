// Repairs keys the one-shot migration dropped: a fix whose English slug equals its old key
// was re-added and then deleted again by the cleanup pass. Any key the UI references that
// is missing from en.json is rebuilt from source-fixes.json.
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { slug } from './keys.mjs';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const enPath = path.join(I18N, 'locales', 'en.json');
const arPath = path.join(I18N, 'locales', 'ar.json');
const en = JSON.parse(fs.readFileSync(enPath, 'utf8'));
const ar = fs.existsSync(arPath) ? JSON.parse(fs.readFileSync(arPath, 'utf8')) : {};
const fixes = JSON.parse(fs.readFileSync(path.join(I18N, 'source-fixes.json'), 'utf8'));

const used = new Set();
for (const f of ['index.html', 'wiring.js', 'bridge-real.js', 'desktop.js']) {
  const text = fs.readFileSync(path.join(WEB, f), 'utf8');
  for (const m of text.matchAll(/data-i18n(?:-html)?="([^"]+)"/g)) used.add(m[1]);
  for (const m of text.matchAll(/data-i18n-attr="([^"]*)"/g)) for (const p of m[1].split(';')) { const i = p.indexOf(':'); if (i > 0) used.add(p.slice(i + 1).trim()); }
  for (const m of text.matchAll(/\bT\(\s*"([^"]+)"/g)) used.add(m[1]);
}

const byKey = new Map();
for (const fix of Object.values(fixes)) byKey.set('t.' + slug(fix.en), fix);

let repaired = 0;
const still = [];
for (const k of used) {
  if (k in en) continue;
  const fix = byKey.get(k);
  if (!fix) { still.push(k); continue; }
  en[k] = fix.en;
  if (!(k in ar)) ar[k] = fix.ar;
  repaired++;
}
const sorted = (o) => Object.fromEntries(Object.keys(o).sort().map((k) => [k, o[k]]));
fs.writeFileSync(enPath, JSON.stringify(sorted(en), null, 2) + '\n');
fs.writeFileSync(arPath, JSON.stringify(sorted(ar), null, 2) + '\n');
console.log(`repaired ${repaired} keys; still missing ${still.length}`);
for (const k of still.slice(0, 10)) console.log('  ', k);
