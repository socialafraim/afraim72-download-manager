// The language picker lists exactly the offered languages, and none of the rest.
//   node menu.mjs [--shot=/path/out.png]
// Loads the real page in headless Chrome (English, then Arabic), reads the topbar submenu
// (#langSubList) and the Settings table (#langTableBody) from the rendered DOM, and compares both to
// languages.json: same set, same order, nothing from the not-offered list. A72_BREAK_MENU=<code>
// serves that language as offered, which is the red-first case.
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { execFile } from 'node:child_process';
import { WEB, LANG } from './paths.mjs';

const CHROME = process.env.CHROME || 'google-chrome';
const shot = (process.argv.find((a) => a.startsWith('--shot=')) || '').slice(7);
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'application/javascript', '.json': 'application/json', '.css': 'text/css', '.svg': 'image/svg+xml' };
const registry = JSON.parse(fs.readFileSync(path.join(LANG, 'languages.json'), 'utf8'));
const brk = process.env.A72_BREAK_MENU;

const server = await new Promise((resolve) => {
  const s = http.createServer((req, res) => {
    const url = decodeURIComponent((req.url || '/').split('?')[0]);
    const rel = url === '/' ? 'index.html' : url.replace(/^\/+/, '');
    if (rel.includes('..')) { res.writeHead(404); res.end('no'); return; }
    if (rel === 'lang/languages.json' && brk) {
      const list = registry.map((l) => (l.code === brk ? { ...l, offered: true } : l));
      res.writeHead(200, { 'Content-Type': TYPES['.json'] }); res.end(JSON.stringify(list)); return;
    }
    const file = rel.startsWith('lang/') ? path.join(LANG, rel.slice(5)) : path.join(WEB, rel);
    fs.readFile(file, (err, buf) => {
      if (err) { res.writeHead(404); res.end('not found'); return; }
      res.writeHead(200, { 'Content-Type': TYPES[path.extname(file)] || 'application/octet-stream' });
      res.end(buf);
    });
  });
  s.listen(0, '127.0.0.1', () => resolve(s));
});
const port = server.address().port;

const run = (args) => new Promise((resolve) => execFile(CHROME, ['--headless=new', '--disable-gpu', '--no-sandbox', '--disable-dev-shm-usage', ...args], { maxBuffer: 128 * 1024 * 1024, timeout: 90000 }, (err, stdout) => resolve(stdout || '')));
const dump = (lang) => run(['--virtual-time-budget=15000', '--dump-dom', `http://127.0.0.1:${port}/index.html?lang=${lang}`]);

const offered = registry.filter((l) => l.offered !== false).map((l) => l.code);
const notOffered = registry.filter((l) => l.offered === false).map((l) => l.code);
const errors = [];
for (const lang of ['en', 'ar']) {
  const dom = await dump(lang);
  const from = dom.indexOf('id="langSubList"');
  const to = dom.indexOf('data-open="set-language"', from);
  const sub = from < 0 ? [] : [...dom.slice(from, to < 0 ? from + 20000 : to).matchAll(/data-lang="([^"]+)"/g)].map((m) => m[1]);
  const rows = (/<tbody id="langTableBody">([\s\S]*?)<\/tbody>/.exec(dom) || ['', ''])[1].split('<tr').length - 1;
  console.log(`${lang}: submenu ${sub.length} [${sub.join(' ')}]  settings table rows ${rows}`);
  if (sub.join() !== offered.join()) errors.push(`${lang}: submenu is [${sub.join(' ')}], registry offers [${offered.join(' ')}]`);
  if (rows !== offered.length) errors.push(`${lang}: settings table has ${rows} rows, registry offers ${offered.length}`);
  const leaked = sub.filter((c) => notOffered.includes(c));
  if (leaked.length) errors.push(`${lang}: not-offered language(s) in the picker: ${leaked.join(', ')}`);
}
if (shot) {
  await run(['--hide-scrollbars', '--window-size=1400,900', '--virtual-time-budget=15000', `--screenshot=${shot}`, `http://127.0.0.1:${port}/index.html?lang=en#set-language`]);
  console.log('screenshot ' + shot);
}
server.close();
console.log(`registry: ${registry.length} languages, ${offered.length} offered, ${notOffered.length} not`);
if (errors.length) { for (const e of errors) console.log('FAIL: ' + e); process.exit(1); }
console.log('menu ok: the picker lists the offered languages and no others');
