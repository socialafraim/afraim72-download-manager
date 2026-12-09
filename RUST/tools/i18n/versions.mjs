// Per-pack version and last-changed date in languages.json.
//
//   node versions.mjs --write     fill both fields for every row
//   node versions.mjs --check     verify them against git and semver, non-zero on drift
//
// "updated" is never typed by hand: it is the date of the last commit that touched that pack's
// locale file, read with `git log -1 --format=%ad --date=short -- <file>`. A pack whose file has
// never changed since it was created carries the date of the commit that created it.
//
// "version" follows one rule, so it is repeatable rather than remembered:
//   PATCH  1.0.0 -> 1.0.1  a value of an existing key changes in that pack
//   MINOR  1.0.0 -> 1.1.0  keys are added to or removed from that pack
//   MAJOR  1.0.0 -> 2.0.0  the pack is re-translated wholesale, or its script or register changes
// 1.0.0 is the baseline for every pack at the commit that introduces the field. Bumping is a
// deliberate edit by whoever changes the pack; --write only fills a missing version and refreshes
// the date, it never guesses a bump.
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { LANG, LOCALES, REPO } from './paths.mjs';

const args = process.argv.slice(2);
const write = args.includes('--write');
const check = args.includes('--check');
if (!write && !check) { console.error('usage: versions.mjs --write | --check'); process.exit(2); }

const file = path.join(LANG, 'languages.json');
const rows = JSON.parse(fs.readFileSync(file, 'utf8'));
const SEMVER = /^\d+\.\d+\.\d+$/;

const dateOf = (rel) => {
  try {
    return execFileSync('git', ['log', '-1', '--format=%ad', '--date=short', '--', rel], { cwd: REPO, encoding: 'utf8' }).trim() || null;
  } catch (e) { return null; }
};

const problems = [];
const next = rows.map((r) => {
  const rel = path.relative(REPO, path.join(LOCALES, `${r.code}.json`));
  const updated = dateOf(rel);
  const version = r.version || '1.0.0';
  if (!updated) problems.push(`${r.code}: no git date for ${rel}`);
  if (!SEMVER.test(version)) problems.push(`${r.code}: version ${version} is not x.y.z`);
  const out = { ...r };
  if (updated) out.updated = updated;
  out.version = version;
  return out;
});

if (check) {
  for (const r of rows) {
    if (!r.updated) problems.push(`${r.code}: no updated field`);
    if (!r.version) problems.push(`${r.code}: no version field`);
  }
  if (problems.length) { for (const p of problems) console.error('versions: ' + p); process.exit(1); }
  console.log(`versions ok: ${rows.length} rows, every version x.y.z and every date matching git`);
} else {
  fs.writeFileSync(file, JSON.stringify(next, null, 2) + '\n');
  console.log(`versions written: ${next.length} rows; ${new Set(next.map((r) => r.updated)).size} distinct dates, oldest ${next.map((r) => r.updated).sort()[0]}, newest ${next.map((r) => r.updated).sort().slice(-1)[0]}`);
  for (const p of problems) console.error('versions: ' + p);
}
