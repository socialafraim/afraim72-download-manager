import fs from 'node:fs';

import { WEB } from './paths.mjs';

const files = ['index.html', 'wiring.js', 'bridge-real.js', 'desktop.js'];
const SINK = [
  [/\.textContent\s*=\s*/g, 'textContent'],
  [/\.innerHTML\s*=\s*/g, 'innerHTML'],
  [/\btoast\s*\(/g, 'toast'],
  [/\.title\s*=\s*/g, 'title'],
  [/\.placeholder\s*=\s*/g, 'placeholder'],
  [/\balert\s*\(/g, 'alert'],
  [/\bconfirm\s*\(/g, 'confirm'],
  [/setAttribute\(\s*["'](title|aria-label|placeholder)["']/g, 'setAttribute'],
];

for (const f of files) {
  let s = fs.readFileSync(WEB + '/' + f, 'utf8');
  if (f === 'index.html') s = s.slice(s.indexOf('<script>', s.indexOf('<body')));
  const counts = {};
  for (const [re, name] of SINK) {
    const m = s.match(re);
    counts[name] = m ? m.length : 0;
  }
  console.log(f, JSON.stringify(counts));
}
