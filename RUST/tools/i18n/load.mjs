// Loads the real UI once per listed language in headless Chrome and proves three things:
// the locale file was applied (not just requested), visible text actually changed, and the
// direction is right for the RTL set. A language that is listed but does not load fails.
//
//   node load.mjs [--only=ar,fr] [--jobs=6] [--shard=i/n]
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { execFile } from 'node:child_process';
import { buildTree, walk, textOf } from './html.mjs';

import { WEB, LANG } from './paths.mjs';
const CHROME = process.env.CHROME || 'google-chrome';
const args = process.argv.slice(2);
const only = (args.find((a) => a.startsWith('--only=')) || '').slice(7).split(',').filter(Boolean);
const jobs = Number((args.find((a) => a.startsWith('--jobs=')) || '--jobs=6').slice(7)) || 6;

const languages = JSON.parse(fs.readFileSync(path.join(LANG, 'languages.json'), 'utf8'));
const picked = only.length ? languages.filter((l) => only.includes(l.code)) : languages;
// --shard=i/n runs every n-th language starting at i (1-based), so CI can split the 76 across jobs
// and each shard stays well inside its timeout. The shards together are exactly the full list.
const shardArg = (args.find((a) => a.startsWith('--shard=')) || '').slice(8);
const [shardI, shardN] = shardArg ? shardArg.split('/').map(Number) : [1, 1];
if (!(shardN >= 1 && shardI >= 1 && shardI <= shardN)) { console.error('bad --shard, want i/n with 1 <= i <= n'); process.exit(2); }
const targets = picked.filter((_, i) => i % shardN === shardI - 1);

const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'application/javascript', '.json': 'application/json', '.css': 'text/css', '.svg': 'image/svg+xml' };

function serve() {
  const server = http.createServer((req, res) => {
    const url = decodeURIComponent((req.url || '/').split('?')[0]);
    const rel = url === '/' ? 'index.html' : url.replace(/^\/+/, '');
    if (rel.includes('..')) { res.writeHead(404); res.end('no'); return; }
    const file = rel.startsWith('lang/') ? path.join(LANG, rel.slice(5)) : path.join(WEB, rel);
    fs.readFile(file, (err, buf) => {
      if (err) { res.writeHead(404, { 'Content-Type': 'text/plain' }); res.end('not found'); return; }
      res.writeHead(200, { 'Content-Type': TYPES[path.extname(file)] || 'application/octet-stream' });
      res.end(buf);
    });
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

function dumpDom(url) {
  return new Promise((resolve) => {
    execFile(CHROME, ['--headless=new', '--disable-gpu', '--no-sandbox', '--disable-dev-shm-usage', '--virtual-time-budget=2500', '--dump-dom', url], { maxBuffer: 64 * 1024 * 1024, timeout: 60000 }, (err, stdout) => resolve(stdout || ''));
  });
}

// key -> rendered text, from the dumped DOM
function collect(dom) {
  const tree = buildTree(dom);
  const map = new Map();
  const empties = [];
  walk(tree, (el) => {
    const key = /\sdata-i18n="([^"]+)"/.exec(el.attrs);
    if (key) {
      const text = textOf(dom, el).replace(/\s+/g, ' ').trim();
      if (!map.has(key[1])) map.set(key[1], text);
      if (!text) empties.push(key[1]);
    }
    const htmlKey = /\sdata-i18n-html="([^"]+)"/.exec(el.attrs);
    if (htmlKey) {
      const text = textOf(dom, el).replace(/\s+/g, ' ').trim();
      if (!map.has(htmlKey[1])) map.set(htmlKey[1], text);
      if (!text) empties.push(htmlKey[1]);
    }
  });
  const htmlTag = /<html([^>]*)>/i.exec(dom);
  const attrs = htmlTag ? htmlTag[1] : '';
  const lang = (/\slang="([^"]*)"/.exec(attrs) || [])[1] || '';
  const dir = (/\sdir="([^"]*)"/.exec(attrs) || [])[1] || '';
  const applied = (/\sdata-i18n-lang="([^"]*)"/.exec(attrs) || [])[1] || '';
  const missing = Number((/\sdata-i18n-missing="([^"]*)"/.exec(attrs) || [])[1] || '0');
  return { map, empties, lang, dir, applied, missing };
}

async function run() {
  const server = await serve();
  const port = server.address().port;
  const base = `http://127.0.0.1:${port}/index.html`;
  const baseDom = await dumpDom(base + '?lang=en');
  const english = collect(baseDom);
  if (!english.map.size) { console.error('the English UI produced no data-i18n nodes — the page did not load'); server.close(); process.exit(1); }

  const results = [];
  let index = 0;
  async function worker() {
    while (index < targets.length) {
      const l = targets[index++];
      const dom = await dumpDom(`${base}?lang=${encodeURIComponent(l.code)}`);
      const got = collect(dom);
      let changed = 0;
      for (const [key, text] of got.map) {
        const en = english.map.get(key);
        if (en !== undefined && text !== en) changed++;
      }
      const known = [...got.map.keys()].filter((k) => english.map.has(k)).length;
      const wantDir = l.dir === 'rtl' ? 'rtl' : 'ltr';
      const problems = [];
      if (got.lang !== l.code) problems.push(`html lang="${got.lang}"`);
      if (got.applied !== l.code) problems.push(`locale not applied (data-i18n-lang="${got.applied}")`);
      if (got.dir !== wantDir) problems.push(`dir="${got.dir}" want ${wantDir}`);
      if (got.empties.length) problems.push(`${got.empties.length} empty nodes (first: ${got.empties[0]})`);
      if (l.code !== 'en' && changed === 0 && (l.coverage || 0) > 0) problems.push('no visible text changed');
      results.push({ code: l.code, keys: known, changed, missing: got.missing, problems });
    }
  }
  await Promise.all(Array.from({ length: Math.min(jobs, targets.length) }, worker));
  server.close();

  results.sort((a, b) => targets.findIndex((t) => t.code === a.code) - targets.findIndex((t) => t.code === b.code));
  let failed = 0;
  for (const r of results) {
    const pct = r.keys ? ((r.changed / r.keys) * 100).toFixed(1) : '0.0';
    const tag = r.problems.length ? 'FAIL' : 'ok  ';
    if (r.problems.length) failed++;
    console.log(`${tag} ${r.code.padEnd(8)} changed ${String(r.changed).padStart(4)}/${String(r.keys).padStart(4)} (${pct}%)  missing-keys ${r.missing}${r.problems.length ? '  — ' + r.problems.join('; ') : ''}`);
  }
  console.log(`\nload test: ${results.length - failed}/${results.length} languages loaded`);
  process.exit(failed ? 1 : 0);
}

run().catch((e) => { console.error(e); process.exit(1); });
