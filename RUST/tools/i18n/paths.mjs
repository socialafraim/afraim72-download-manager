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
// The loader reads <data dir>/lang and nothing else, so the strings live in the tree at exactly that
// shape: languages.json, locales/<code>.json with their sidecars beside them, and catalog.build.json,
// a build artefact the loader ignores by name (not a locale, and not the bundle-shaped catalog.json
// it would try to absorb). Build metadata that never ships stays in RUST/web/i18n.
export const LANG = path.join(REPO, 'RUST', 'crates', 'afraim72-core', 'assets', 'lang');
export const I18N = LANG;
export const LOCALES = path.join(LANG, 'locales');
export const CATALOG = path.join(LANG, 'catalog.build.json');
export const META = path.join(WEB, 'i18n');
export default WEB;
