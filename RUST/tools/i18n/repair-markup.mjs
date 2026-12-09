// Empties the inner content of every element that already carries a key, so no English
// text survives in the markup next to its key. Nested elements are skipped: the outer key
// already covers them.
'use strict';

import fs from 'node:fs';
import { buildTree, walk } from './html.mjs';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const file = WEB + '/index.html';
const html = fs.readFileSync(file, 'utf8');
const bodyStart = html.indexOf('<body');
const scriptStart = html.indexOf('<script', bodyStart);
const region = html.slice(bodyStart, scriptStart);
const tree = buildTree(region);

const hasKey = (el) => /\sdata-i18n(-html)?\s*=/.test(el.attrs);
const edits = [];
let n = 0;
walk(tree, (el) => {
  let p = el.parent;
  while (p) {
    if (p.attrs && hasKey(p)) return;
    p = p.parent;
  }
  if (!hasKey(el)) return;
  const inner = html.slice(bodyStart + el.innerStart, bodyStart + el.innerEnd);
  if (!inner.trim()) return;
  n++;
  edits.push({ start: bodyStart + el.innerStart, end: bodyStart + el.innerEnd, text: '' });
});
edits.sort((a, b) => b.start - a.start);
let out = html;
for (const e of edits) out = out.slice(0, e.start) + out.slice(e.end);
fs.writeFileSync(file, out);
console.log(`cleared inner content of ${n} elements carrying keys`);
