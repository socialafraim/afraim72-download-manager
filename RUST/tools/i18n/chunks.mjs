// Splits the translatable catalog into numbered chunks and merges translations back.
// Chunks are { "0": "English text", ... } so a translation can be written as
// { "0": "…" } and is matched by number, never by position.
//   node chunks.mjs split [size]
//   node chunks.mjs show <file>
//   node chunks.mjs merge <code>
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { isDNT } from './dnt.mjs';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const TMP = path.join(I18N, 'translate');
const en = JSON.parse(fs.readFileSync(path.join(I18N, 'locales', 'en.json'), 'utf8'));
const keys = Object.keys(en).filter((k) => !isDNT(k, en[k]));
const mode = process.argv[2] || 'split';

if (mode === 'split') {
  const size = Number(process.argv[3] || 190);
  fs.mkdirSync(TMP, { recursive: true });
  for (const f of fs.readdirSync(TMP)) if (/^(en|t)-/.test(f)) fs.unlinkSync(path.join(TMP, f));
  let n = 0;
  for (let i = 0; i < keys.length; i += size) {
    const part = {};
    keys.slice(i, i + size).forEach((k, j) => { part[String(i + j)] = en[k]; });
    fs.writeFileSync(path.join(TMP, `en-${String(n).padStart(2, '0')}.json`), JSON.stringify(part, null, 1) + '\n');
    n++;
  }
  console.log(`split ${keys.length} translatable keys into ${n} chunks of ${size}`);
} else if (mode === 'show') {
  const part = JSON.parse(fs.readFileSync(path.join(TMP, process.argv[3]), 'utf8'));
  for (const [i, v] of Object.entries(part)) console.log(i + '|' + v);
} else if (mode === 'merge') {
  const code = process.argv[3];
  if (!code) throw new Error('merge needs a language code');
  const files = fs.readdirSync(TMP).filter((f) => f.startsWith(code + '-')).sort();
  const out = {};
  let n = 0;
  for (const f of files) {
    const part = JSON.parse(fs.readFileSync(path.join(TMP, f), 'utf8'));
    for (const [i, v] of Object.entries(part)) {
      const key = keys[Number(i)];
      if (!key) throw new Error(`${f}: index ${i} is outside the catalog`);
      out[key] = v;
      n++;
    }
  }
  const existing = path.join(I18N, 'locales', code + '.json');
  const prev = fs.existsSync(existing) ? JSON.parse(fs.readFileSync(existing, 'utf8')) : {};
  const merged = { ...prev, ...out };
  fs.writeFileSync(existing, JSON.stringify(Object.fromEntries(Object.keys(merged).sort().map((k) => [k, merged[k]])), null, 2) + '\n');
  console.log(`merged ${n} values into locales/${code}.json (${Object.keys(merged).length} keys total, ${keys.length} translatable)`);
}
