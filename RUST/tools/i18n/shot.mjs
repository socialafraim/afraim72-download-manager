// Screenshots the kit for a language, for visual checks.
//   node shot.mjs <lang> <out.png> [urlSuffix]
'use strict';

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import http from 'node:http';
import { execFile } from 'node:child_process';

import { WEB, LANG } from './paths.mjs';
const CHROME = process.env.CHROME || 'google-chrome';
const lang = process.argv[2] || 'en';
const out = process.argv[3] || path.join(os.tmpdir(), 'shot.png');
const suffix = process.argv[4] || '';
const scale = process.env.A72_SCALE || '2';

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'application/javascript', '.json': 'application/json', '.css': 'text/css', '.svg': 'image/svg+xml' };
const server = http.createServer((req, res) => {
  const url = decodeURIComponent((req.url || '/').split('?')[0]);
  const rel = url === '/' ? 'index.html' : url.replace(/^\/+/, '');
  fs.readFile(path.join(WEB, rel), (err, buf) => {
    if (err) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'Content-Type': TYPES[path.extname(rel)] || 'application/octet-stream' });
    res.end(buf);
  });
});
server.listen(0, '127.0.0.1', () => {
  const url = `http://127.0.0.1:${server.address().port}/index.html?lang=${lang}${suffix}`;
  execFile(CHROME, ['--headless=new', '--disable-gpu', '--no-sandbox', '--hide-scrollbars', '--window-size=1440,980', `--force-device-scale-factor=${scale}`, '--virtual-time-budget=3000', `--screenshot=${out}`, url], (err, stdout, stderr) => {
    server.close();
    if (err) { console.error(stderr || err.message); process.exit(1); }
    console.log('wrote', out, fs.existsSync(out) ? fs.statSync(out).size + ' bytes' : 'MISSING');
  });
});
