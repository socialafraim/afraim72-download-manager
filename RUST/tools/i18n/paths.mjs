// Where the web kit lives, resolved from this file's own location so every tool here runs from
// any checkout: CI, a fresh clone, a work tree. Nothing in this directory may name an absolute path.
//   A72_WEB   optional override, the web directory itself
//   A72_ROOT  optional override, the repository root (the directory holding RUST/Cargo.toml)
'use strict';

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));

const isRepoRoot = (dir) =>
  fs.existsSync(path.join(dir, 'RUST', 'Cargo.toml')) && fs.existsSync(path.join(dir, 'RUST', 'web'));

function findRoot(from) {
  let dir = path.resolve(from);
  for (;;) {
    if (isRepoRoot(dir)) return dir;
    const parent = path.dirname(dir);
    if (parent === dir) return null;
    dir = parent;
  }
}

const ROOT = process.env.A72_ROOT ? path.resolve(process.env.A72_ROOT) : findRoot(HERE);

if (!process.env.A72_WEB && !ROOT) {
  console.error(`i18n tools: no repository root above ${HERE}; set A72_ROOT or A72_WEB`);
  process.exit(2);
}

export const REPO = ROOT || path.resolve(process.env.A72_WEB, '..', '..');
export const WEB = process.env.A72_WEB ? path.resolve(process.env.A72_WEB) : path.join(ROOT, 'RUST', 'web');
export const I18N = path.join(WEB, 'i18n');
export const LOCALES = path.join(I18N, 'locales');
export default WEB;
