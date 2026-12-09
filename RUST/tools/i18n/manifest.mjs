// Records the files whose behaviour is what check.mjs measures, so a partial merge fails loudly
// instead of printing a plausible number.
//
//   node manifest.mjs --write    record the current copies
//   node manifest.mjs --check    verify against the record, non-zero on any difference
//
// Why this exists: check.mjs takes its numbers from dnt.mjs (the data/language split), source.mjs
// (the staleness verdict), embedded.mjs (the drift table and allow-list audit), and from the page
// files it scans for use. A tree that merges check.mjs without one of them does not crash, it
// measures something else: an older dnt.mjs once moved nine keys out of the denominator and
// reported 1224 language keys where the catalogue has 1233. Nothing was red.
//
// Covered: every tool in this directory, the policy files in RUST/web/i18n, and the five page
// files check.mjs scans. Not covered, on purpose: the locale packs and en.json (they change every
// round), runs.json (rewritten by every gate run), patches/ (regenerated per round) and
// translate/ (a working directory), and pending-consumer.json, which gains and loses entries with the
// work itself. Covering any of those would mean regenerating the manifest so often that
// regenerating it would stop meaning anything, and a stale copy of any of them fails loudly
// (an unclaimed key, or an entry the page paints) rather than quietly measuring something else.
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

import { REPO, WEB } from './paths.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const OUT = path.join(HERE, 'MANIFEST.json');
const args = process.argv.slice(2);
const write = args.includes('--write');
const check = args.includes('--check');
if (!write && !check) { console.error('usage: node manifest.mjs --write | --check'); process.exit(2); }

const rel = (abs) => path.relative(REPO, abs).split(path.sep).join('/');
const hashOf = (abs) => crypto.createHash('sha256').update(fs.readFileSync(abs)).digest('hex');

const covered = [];
for (const f of fs.readdirSync(HERE)) {
  if (f.endsWith('.mjs')) covered.push(path.join(HERE, f));
}
for (const f of ['allow-english.json', 'dnt.json', 'native-ui-keys.json', 'source-fixes.json']) {
  covered.push(path.join(WEB, 'i18n', f));
}
for (const f of ['index.html', 'i18n.js', 'wiring.js', 'bridge-real.js', 'desktop.js']) covered.push(path.join(WEB, f));

const files = {};
for (const abs of covered.sort()) {
  if (!fs.existsSync(abs)) { console.error(`manifest: ${rel(abs)} does not exist`); process.exit(1); }
  files[rel(abs)] = hashOf(abs);
}

if (write) {
  const doc = {
    _note: 'sha256 of every file whose behaviour is what check.mjs measures: this directory\'s tools, the policy files in RUST/web/i18n, and the page files the check scans. Locale packs, en.json, runs.json, patches/ and translate/ are not covered because they change on purpose. A mismatch means the tree has a different copy of a file than the gate was written against, not that the manifest is stale.',
    _command: 'node RUST/tools/i18n/manifest.mjs --write',
    files,
  };
  fs.writeFileSync(OUT, JSON.stringify(doc, null, 2) + '\n');
  console.log(`manifest written: ${Object.keys(files).length} file(s) -> ${rel(OUT)}`);
  process.exit(0);
}

if (!fs.existsSync(OUT)) {
  console.error(`manifest: ${rel(OUT)} is missing; run: node RUST/tools/i18n/manifest.mjs --write`);
  process.exit(2);
}
const doc = JSON.parse(fs.readFileSync(OUT, 'utf8'));
let bad = 0;
for (const [r, want] of Object.entries(doc.files || {})) {
  const abs = path.join(REPO, r);
  const got = fs.existsSync(abs) ? hashOf(abs) : null;
  if (got !== want) {
    bad++;
    console.error(`manifest: ${r} is ${got ? got.slice(0, 16) : 'missing'} but MANIFEST.json records ${String(want).slice(0, 16)}; run: node RUST/tools/i18n/manifest.mjs --write`);
  }
}
if (bad) process.exit(2);
console.log(`manifest ok: ${Object.keys(doc.files || {}).length} file(s) match`);
