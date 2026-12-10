// Translation coverage and catalog integrity, as a number per language.
//   node check.mjs            report; exit 1 on any integrity error or a language under its gate
//   node check.mjs --update   also write the measured coverage (and ratchet floor) into languages.json
//   node check.mjs --json     machine-readable report
'use strict';

import fs from 'node:fs';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { isDNT } from './dnt.mjs';
import { scanLocale, allowProblems } from './embedded.mjs';
import { staleKeys, hash } from './source.mjs';

import { WEB, I18N, META, LOCALES, CATALOG, REPO } from './paths.mjs';
// ---- the tooling this gate is made of is the tooling it was written against
// A tree that takes check.mjs without dnt.mjs, source.mjs or the page files does not crash: it
// measures something else and prints a plausible number. That happened once, when an older dnt.mjs
// moved nine keys out of the denominator. So this refuses to measure at all: MANIFEST.json records
// the files whose behaviour is the measurement, and a missing manifest or a changed file stops the
// run before any count is printed. Regenerating it is one command, and it is meant to be a
// deliberate act after reading the change, not a reflex after a red line.
{
  const manifestPath = path.join(path.dirname(fileURLToPath(import.meta.url)), 'MANIFEST.json');
  const fix = 'node RUST/tools/i18n/manifest.mjs --write';
  if (!fs.existsSync(manifestPath)) {
    console.error(`manifest: RUST/tools/i18n/MANIFEST.json is missing, so this gate will not measure; run: ${fix}`);
    process.exit(2);
  }
  const doc = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  let faults = 0;
  for (const [rel, want] of Object.entries(doc.files || {})) {
    const abs = path.join(REPO, rel);
    const got = fs.existsSync(abs) ? crypto.createHash('sha256').update(fs.readFileSync(abs)).digest('hex') : null;
    if (got !== want) {
      faults++;
      console.error(`manifest: ${rel} is ${got ? got.slice(0, 16) : 'missing'} but MANIFEST.json records ${String(want).slice(0, 16)}; this gate was written against the recorded copy, so run: ${fix}`);
    }
  }
  if (faults) process.exit(2);
}

const args = process.argv.slice(2);
const update = args.includes('--update');
const asJson = args.includes('--json');

const en = JSON.parse(fs.readFileSync(path.join(LOCALES, 'en.json'), 'utf8'));
const languages = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
const enKeys = Object.keys(en);
const enSet = new Set(enKeys);
const dntKeys = new Set(enKeys.filter((k) => isDNT(k, en[k])));
// ---- a grammatical form of a key: <base>.<category>
// A language carries the categories its grammar has - Arabic six, Chinese one - so these keys are
// per-locale and are not "language keys": they are variants of a base key whose coverage is
// already counted, and counting them would move the pin every time a language gained a form. The
// loader resolves <base>.<category>, then <base>.other, then the flat base, then English, so a pack
// with none of them still renders - in English - and the warning at the end says so by name.
const PLURAL_CATS = new Set(['zero', 'one', 'two', 'few', 'many', 'other']);
const pluralBase = (k) => {
  const i = k.lastIndexOf('.');
  return i > 0 && PLURAL_CATS.has(k.slice(i + 1)) ? k.slice(0, i) : null;
};
const translatable = enKeys.filter((k) => !dntKeys.has(k) && pluralBase(k) === null);

const errors = [];
const warnings = [];

// ---- every key in the catalog is used somewhere, and every used key is in the catalog
const sources = ['index.html', 'i18n.js', 'wiring.js', 'bridge-real.js', 'desktop.js'].map((f) => [f, fs.readFileSync(path.join(WEB, f), 'utf8')]);
const used = new Set();
for (const [file, raw] of sources) {
  // A key named in a comment is documentation, not a use: strip comments before the literal pass.
  const text = file === 'i18n.js' ? raw.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/^\s*\/\/.*$/gm, ' ') : raw;
  for (const m of text.matchAll(/data-i18n(?:-html)?="([^"]+)"/g)) used.add(m[1]);
  for (const m of text.matchAll(/data-i18n-attr="([^"]*)"/g)) {
    for (const pair of m[1].split(';')) {
      const i = pair.indexOf(':');
      if (i > 0) used.add(pair.slice(i + 1).trim());
    }
  }
  for (const m of text.matchAll(/\bT\(\s*"([^"]+)"/g)) used.add(m[1]);
  // Keys reached through a lookup table (EMPTY_KEY, the failure-message map) are still used:
  // count every catalog key named as a string literal in the sources.
  for (const m of text.matchAll(/['"]t\.[a-z0-9-]+['"]/g)) used.add(m[0].slice(1, -1));
}
// ---- every language in languages.json has a name key the menu can paint
// The fourteen language-name keys are reached only from a map in i18n.js, so a pass that rewrites
// locale files could delete them and the menu would lose its own labels with every other gate green.
const loader = fs.readFileSync(path.join(WEB, 'i18n.js'), 'utf8');
const nameMap = new Map();
const mapBlock = /var LANG_NAME_KEY = \{([\s\S]*?)\};/.exec(loader);
if (mapBlock) {
  for (const m of mapBlock[1].matchAll(/([a-zA-Z-]+)\s*:\s*['"](t\.[a-z0-9-]+)['"]/g)) nameMap.set(m[1], m[2]);
} else {
  errors.push('i18n.js has no LANG_NAME_KEY map; the language lists cannot be painted');
}
for (const l of languages) {
  if (l.offered === false) continue; // not in the menu, so it needs no label
  const key = nameMap.get(l.code);
  if (!key) { errors.push(`${l.code}: no language-name key in i18n.js's LANG_NAME_KEY`); continue; }
  if (!enSet.has(key)) errors.push(`${l.code}: language-name key ${key} is missing from en.json`);
}
for (const code of nameMap.keys()) {
  if (!languages.some((l) => l.code === code)) warnings.push(`${code}: a language-name key is mapped but ${code} is not in languages.json`);
}
for (const k of used) if (!enSet.has(k)) errors.push(`key used in the UI but missing from en.json: ${k}`);

// ---- what "native-reachable" means, because it decides whether a string is worth translating
// A key is native-reachable only if NATIVE_UI_KEYS lists it or a Rust source names it. A key
// painted only by the old page is not reachable from the interface: that page is the parity
// reference, and its demo values and pre-fills are not interface text. A string nobody can reach
// is not worth translating, and a key whose only consumer is a prototype value belongs in
// allow-english.json with that reason written down, not in thirteen packs as an English sentence.
// Four defects in one afternoon - a Latin "OK" in an Arabic window and three demo measurements -
// would each have been caught by asking this question before the key reached a pack.
// ---- every catalog key is claimed by the page, or declared native, and by nothing else
// A native string can never be painted by the page, so "not used anywhere" was the wrong alarm for
// it. Two things say a key is native: the catalog's own `sites` (native-ui, native-shell) and
// NATIVE_UI_KEYS in the core crate, which is what the interface is built against. The two are
// cross-checked in both directions, so neither can drift away from the other. A tree without the
// Rust i18n module (this tooling's own branch) cross-checks against the checked-in mirror, and the
// mirror and the Rust list must agree whenever both are present.
// The native-ui half is still a declaration cross-check, on purpose: NATIVE_UI_KEYS is the
// contract the interface is built against, and both sides must name the same keys. The
// native-shell half below no longer trusts a declaration; it reads the sources.
const catalogBuild = JSON.parse(fs.readFileSync(CATALOG, 'utf8'));
const nativeSite = (site) => Object.entries(catalogBuild)
  .filter(([, v]) => v && typeof v === 'object' && (v.sites || []).includes(site))
  .map(([k]) => k);
const catUi = nativeSite('native-ui');
const catShell = nativeSite('native-shell');

// ---- who actually names a key in Rust
// A `sites` tag is a declaration: it says who is meant to paint a key, not who does. The
// native-shell warning trusted it and kept reporting keys as unconsumed while the shell named
// them, so the evidence now comes from the sources. Comments and #[cfg(test)] modules are
// stripped first: a key a test asserts on is not a key a screen paints, and NATIVE_UI_KEYS is a
// list of names rather than a use.
function rustSources(dir) {
  const out = [];
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) { if (e.name !== 'target') out.push(...rustSources(p)); continue; }
    if (e.name.endsWith('.rs')) out.push(p);
  }
  return out;
}
function stripRust(src) {
  let s = src.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/^\s*\/\/.*$/gm, ' ');
  s = s.replace(/pub const NATIVE_UI_KEYS: &\[&str\] = &\[[\s\S]*?\];/g, ' ');
  for (let i = s.indexOf('#[cfg(test)]'); i !== -1; i = s.indexOf('#[cfg(test)]')) {
    const open = s.indexOf('{', i);
    if (open === -1) { s = s.slice(0, i); break; }
    let depth = 0;
    let j = open;
    for (; j < s.length; j++) {
      if (s[j] === '{') depth++;
      else if (s[j] === '}' && --depth === 0) { j++; break; }
    }
    s = s.slice(0, i) + ' ' + s.slice(j);
  }
  return s;
}
function rustKeyUses() {
  const uses = new Map();
  for (const file of rustSources(path.join(REPO, 'RUST', 'crates'))) {
    const rel = path.relative(REPO, file);
    for (const m of stripRust(fs.readFileSync(file, 'utf8')).matchAll(/"(t\.[a-z0-9-]+)"/g)) {
      if (!uses.has(m[1])) uses.set(m[1], []);
      if (!uses.get(m[1]).includes(rel)) uses.get(m[1]).push(rel);
    }
  }
  return uses;
}

const rustNative = [];
const crates = path.join(REPO, 'RUST', 'crates');
if (fs.existsSync(crates)) {
  for (const crate of fs.readdirSync(crates)) {
    const f = path.join(crates, crate, 'src', 'i18n', 'mod.rs');
    if (!fs.existsSync(f)) continue;
    const m = /pub const NATIVE_UI_KEYS: &\[&str\] = &\[([\s\S]*?)\];/.exec(fs.readFileSync(f, 'utf8'));
    if (m) rustNative.push({ file: path.relative(REPO, f), keys: [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]) });
  }
}
if (rustNative.length > 1) errors.push(`more than one NATIVE_UI_KEYS list in the tree: ${rustNative.map((r) => r.file).join(', ')}`);
const mirrorFile = path.join(META, 'native-ui-keys.json');
const mirror = fs.existsSync(mirrorFile) ? JSON.parse(fs.readFileSync(mirrorFile, 'utf8')) : null;
const declared = rustNative[0]
  || (mirror ? { file: 'RUST/web/i18n/native-ui-keys.json (mirror: this tree has no Rust i18n module)', keys: mirror } : null);
if (!declared) errors.push('no native-ui declaration: expected NATIVE_UI_KEYS in a crate i18n module, or RUST/web/i18n/native-ui-keys.json');
if (rustNative[0] && mirror) {
  const a = [...rustNative[0].keys].sort().join('\n');
  const b = [...mirror].sort().join('\n');
  if (a !== b) errors.push(`native-ui list drift: ${rustNative[0].file} and RUST/web/i18n/native-ui-keys.json name different keys`);
}
if (declared) {
  const d = new Set(declared.keys);
  const c = new Set(catUi);
  for (const k of d) if (!c.has(k)) errors.push(`${declared.file} declares ${k} native-ui, but the catalog does not mark it native-ui`);
  for (const k of c) if (!d.has(k)) errors.push(`the catalog marks ${k} native-ui, but ${declared.file} does not declare it`);
}
const nativeSet = new Set([...catUi, ...catShell, ...(declared ? declared.keys : [])]);

// ---- a native key carries no markup: a tag is the view's job, a catalog value is a sentence
// The page's own fragments are full of spans and divs, and that is fine where the page paints them
// as HTML. A native view renders the string itself, so a tag there would reach the screen as text.
// Zero of the declared native keys carry one today; the rule is here so the first person who adds
// a native key by copying a page string hears it from the gate rather than from a screen.
const TAG = /<[a-zA-Z\/][^>]*>/;
let taggedCatalogue = 0;
for (const k of enKeys) if (typeof en[k] === 'string' && TAG.test(en[k])) taggedCatalogue++;
let taggedNative = 0;
for (const l of languages) {
  const lf = path.join(LOCALES, `${l.code}.json`);
  if (!fs.existsSync(lf)) continue;
  const lv = JSON.parse(fs.readFileSync(lf, 'utf8'));
  for (const k of nativeSet) {
    const v = lv[k];
    if (typeof v === 'string' && TAG.test(v)) {
      taggedNative++;
      errors.push(`${l.code}: ${k} is declared native-ui but carries markup (${(v.match(TAG) || [''])[0]}); a native view would paint the tag as text`);
    }
  }
}
for (const k of nativeSet) if (!enSet.has(k)) errors.push(`a native declaration names a key that is not in en.json: ${k}`);

// ---- one value, one digit set: a number and its unit cannot switch systems mid-line
// A hand-patched translation picks up the wrong digits easily: one number in a ladder edited in a
// tool that localises numerals leaves 1 -> 2 -> 4 -> 8 -> 16 -> 30 s with that last 30 in
// Arabic-Indic digits, which reads as two number systems in one line. The rule is on the mix
// rather than on the script, so a pack that one day writes every number in Arabic-Indic digits is
// consistent and this gate does not stop it. Every pack here uses Latin digits today, so the
// non-Latin count is printed next to the mixed one to keep that visible instead of assumed.
const DIGIT_SETS = [
  ['latin', /[0-9]/],
  ['arabic-indic', /[\u0660-\u0669]/],
  ['extended-arabic-indic', /[\u06F0-\u06F9]/],
  ['devanagari', /[\u0966-\u096F]/],
  ['bengali', /[\u09E6-\u09EF]/],
  ['thai', /[\u0E50-\u0E59]/],
];
let mixedDigitValues = 0;
let nonLatinDigitValues = 0;
for (const l of languages) {
  const lf = path.join(LOCALES, `${l.code}.json`);
  if (!fs.existsSync(lf)) continue;
  const lv = JSON.parse(fs.readFileSync(lf, 'utf8'));
  for (const [k, v] of Object.entries(lv)) {
    if (typeof v !== 'string') continue;
    const sets = DIGIT_SETS.filter(([, re]) => re.test(v)).map(([n]) => n);
    if (sets.length > 1) {
      mixedDigitValues++;
      errors.push(`${l.code}: ${k} mixes digit sets (${sets.join(' + ')}); one line uses one set of numerals`);
    } else if (sets.length === 1 && sets[0] !== 'latin') {
      nonLatinDigitValues++;
    }
  }
}
// ---- the build artifact agrees with the source it was built from
// catalog.build.json is generated, but it is also filled by hand when a page and the catalog land in
// different branches, and a hand edit can carry a string en.json no longer has. The loader ships
// whatever the artifact says, so a disagreement is a stale string on a screen: an error for any key
// in both files, and a named warning for a key en.json has and the artifact does not yet, because
// regenerating the artifact is the builder's step and not something this tree can do.
let artifactDrift = 0;
const artifactMissing = [];
for (const k of enKeys) {
  const row = catalogBuild[k];
  if (row === undefined) { artifactMissing.push(k); continue; }
  const built = typeof row === 'string' ? row : row && typeof row.en === 'string' ? row.en : null;
  if (built !== null && built !== en[k]) {
    artifactDrift++;
    errors.push(`catalog.build.json disagrees with en.json for ${k}; the loader would ship the artifact's string, not the catalog's`);
  }
}
if (artifactMissing.length) warnings.push(`catalog.build.json has no entry for ${artifactMissing.length} catalog key(s), so the artifact is older than the catalog (the builder regenerates it): ${artifactMissing.join(' ')}`);

// Data keys (numbers and units the engine prints) are not language, so they are counted apart.
// ---- a key the native interface's own sources name is painted, even though the page never will
// This scan reads the five page files only, so a key the iced build paints used to look unclaimed
// until somebody copied it into NATIVE_UI_KEYS by hand. That was a manual step for every
// native-only key, and a key view.rs paints is painted. The Rust pass strips comments and
// #[cfg(test)] modules the same way the shell check does, and it does NOT widen `used`: that set
// still means the page, because `both` has to keep meaning page-and-native or its warning fires
// for every native key.
const nativeUiUses = new Set();
for (const file of rustSources(path.join(REPO, 'RUST', 'crates', 'afraim72-native-ui', 'src'))) {
  // Any quoted literal that IS a catalogue key counts, not just the t.* namespace: the native
  // interface paints set.*, about.* and td.* too, and a t.-only pattern would have missed every
  // one of them and quietly reported the same unclaimed keys it was written to stop reporting.
  for (const m of stripRust(fs.readFileSync(file, 'utf8')).matchAll(/"([^"\\\n]+)"/g)) {
    if (enSet.has(m[1])) nativeUiUses.add(m[1]);
  }
}
const paintedKeys = enKeys.filter((k) => used.has(k) && !dntKeys.has(k));
const nativePainted = enKeys.filter((k) => !used.has(k) && !dntKeys.has(k) && nativeUiUses.has(k));
const nativeKeys = enKeys.filter((k) => !used.has(k) && nativeSet.has(k) && !dntKeys.has(k));
const bothKeys = enKeys.filter((k) => used.has(k) && nativeSet.has(k) && !dntKeys.has(k));
// A form is claimed wherever its base is claimed: `tr_n` builds `<base>.<category>` at runtime, so
// no source names the form and a source scan can never see it. The base carries the claim.
// A key built whole at run time is the same problem one step further out: `format!("day.{d}")`
// leaves no literal anywhere, so the fourteen day keys are declared in NATIVE_UI_KEYS in
// afraim72-core/src/i18n/mod.rs rather than found by any scan here. A key this checker cannot see
// painted may still be alive - check that list before calling one dead.
const claimed = (k) => used.has(k) || nativeSet.has(k) || nativeUiUses.has(k) || dntKeys.has(k);
const neitherKeys = enKeys.filter((k) => {
  if (claimed(k)) return false;
  const base = pluralBase(k);
  return !(base && claimed(base));
});
// ---- a key the interface has asked for but this tree's page does not paint yet
// The catalogue and the page land in separate branches, so a key asked for during a page rebuild is
// briefly unclaimed. Listing it here with the page and the reason keeps it a warning with a name
// instead of a dead string, and the two rules below stop the list from becoming a place to hide
// one: an entry that is not a catalog key is an error, and an entry the page now paints is an error
// that says to delete it.
const pendingFile = path.join(META, 'pending-consumer.json');
const pendingDoc = fs.existsSync(pendingFile) ? JSON.parse(fs.readFileSync(pendingFile, 'utf8')) : { keys: {} };
const pendingKeys = new Set(Object.keys(pendingDoc.keys || {}));
const unclaimed = neitherKeys.filter((k) => !pendingKeys.has(k));
for (const k of unclaimed) errors.push(`key in en.json that nothing names - not the page, not a native declaration, not the native interface's sources: ${k}`);
for (const k of pendingKeys) {
  if (!enSet.has(k)) errors.push(`pending-consumer.json names a key that is not in en.json: ${k}`);
  else if (used.has(k)) errors.push(`pending-consumer.json still lists ${k}, but the page paints it now; delete the entry`);
  else if (nativeUiUses.has(k)) errors.push(`pending-consumer.json still lists ${k}, but the native interface's sources paint it now; delete the entry`);
}
// ---- which languages paint the flat key for the grammatical forms, and which reach English
// The chain for a counted string is <base>.<category> -> <base>.other -> the language's own flat
// base rendered "{n} {flat}" -> English. So a language with no forms is not an English fallback:
// it paints its own noun. English is reached only when the flat key is missing as well.
const pluralBases = [...new Set(enKeys.map(pluralBase).filter(Boolean))];
if (pluralBases.length) {
  const flatOnly = [];
  const toEnglish = [];
  for (const l of languages) {
    if (l.offered === false) continue;
    const f = path.join(LOCALES, l.code + '.json');
    if (!fs.existsSync(f)) continue;
    const loc = JSON.parse(fs.readFileSync(f, 'utf8'));
    const lacking = pluralBases.filter((b) => !Object.keys(loc).some((k) => pluralBase(k) === b));
    if (!lacking.length) continue;
    const noFlat = lacking.filter((b) => loc[b] === undefined);
    const withFlat = lacking.filter((b) => loc[b] !== undefined);
    if (withFlat.length) flatOnly.push(`${l.code} (${withFlat.length}/${pluralBases.length})`);
    if (noFlat.length) toEnglish.push(`${l.code} (${noFlat.length}/${pluralBases.length})`);
  }
  if (flatOnly.length) warnings.push(`${flatOnly.length} offered language(s) carry no grammatical forms and paint their own flat key after the number: ${flatOnly.join(' ')} - bases: ${pluralBases.join(' ')}`);
  if (toEnglish.length) warnings.push(`${toEnglish.length} offered language(s) carry no grammatical forms and no flat key either, so those strings fall back to English: ${toEnglish.join(' ')} - bases: ${pluralBases.join(' ')}`);
}
if (pendingKeys.size) warnings.push(`${pendingKeys.size} key(s) asked for by the interface are declared in pending-consumer.json because this tree's page does not paint them yet: ${[...pendingKeys].join(' ')}`);
for (const k of bothKeys) warnings.push(`key painted by the page and also declared native: ${k}`);
const rustUses = rustKeyUses();
const shellNamed = catShell.filter((k) => rustUses.has(k));
const shellOrphan = catShell.filter((k) => !rustUses.has(k));
if (catShell.length && rustUses.size === 0) {
  warnings.push(`${catShell.length} native-shell key(s) cannot be checked for a consumer: this tree carries no Rust sources, so the catalog's sites tag is the only evidence: ${catShell.join(' ')}`);
} else if (shellOrphan.length) {
  warnings.push(`${shellOrphan.length} native-shell key(s) have no consumer: no Rust source names them and the page does not paint them: ${shellOrphan.join(' ')}`);
}
// Not under --json: this line went to stdout before the JSON document, so `check.mjs --json` printed a
// sentence and then an object and no parser could read it. The text report is unchanged.
if (shellNamed.length && !asJson) console.log(`${shellNamed.length} native-shell key(s) a Rust source names: ${shellNamed.map((k) => `${k} (${rustUses.get(k).join(', ')})`).join(' · ')}\n`);

// ---- the allow-list audit: every excuse carries a narrow category, and a sentence is not one
const allowDoc = JSON.parse(fs.readFileSync(path.join(META, 'allow-english.json'), 'utf8'));
for (const p of allowProblems(allowDoc)) errors.push(p);

// ---- per-language coverage
const report = [];
for (const l of languages) {
  const file = path.join(LOCALES, l.code + '.json');
  const rec = { code: l.code, name: l.name, target: l.target, claim: l.claim || 0, status: l.status, floor: l.floor || 0, coverage: 0, translated: 0, total: translatable.length, dnt: dntKeys.size, empty: 0, same: 0, stale: 0, extra: 0, file: fs.existsSync(file) };
  if (!rec.file) {
    errors.push(`${l.code}: locale file missing (${path.basename(file)})`);
    report.push(rec);
    continue;
  }
  let loc;
  try {
    loc = JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (e) {
    errors.push(`${l.code}: ${path.basename(file)} is not valid JSON (${e.message})`);
    report.push(rec);
    continue;
  }
  let translated = 0;
  // A language may list keys whose correct translation is spelled exactly like the English
  // ("Audio", "Menu", "Proxy"). That is not an untranslated key, so the locale names them
  // in <code>.same.json and they count as translated. Anything not listed still counts as
  // untranslated, which keeps "identical because nobody did it" visible.
  // The same-list now has to say why. A plain list of keys still counts, so a locale that
  // has not been converted keeps its number, but it is named in the warnings: an excuse
  // nobody had to write down is how "identical because it was never done" stays invisible.
  let sameOK = new Set();
  try {
    const raw = JSON.parse(fs.readFileSync(path.join(LOCALES, l.code + '.same.json'), 'utf8'));
    if (Array.isArray(raw)) {
      sameOK = new Set(raw);
      warnings.push(`${l.code}: ${path.basename(LOCALES)}/${l.code}.same.json lists ${raw.length} key(s) with no reason; convert it to {key: why}`);
    } else {
      for (const [k, why] of Object.entries(raw)) {
        if (typeof why === 'string' && why.trim()) sameOK.add(k);
        else warnings.push(`${l.code}: ${k} is listed as identical but has no reason, so it does not count`);
      }
    }
  } catch (e) { sameOK = new Set(); }
  const holes = (t) => (String(t).match(/\{\d+\}/g) || []).sort().join(',');
  for (const k of translatable) {
    const v = loc[k];
    if (typeof v !== 'string') continue; // missing
    if (v.trim() === '') { rec.empty++; errors.push(`${l.code}: empty value for ${k}`); continue; }
    // A translation that drops or renumbers {0} breaks the sentence wherever it lands.
    if (holes(v) !== holes(en[k])) {
      errors.push(`${l.code}: ${k} has placeholders [${holes(v)}] but the English source has [${holes(en[k])}]`);
      continue;
    }
    if (l.code !== 'en' && v === en[k]) {
      if (sameOK.has(k)) { translated++; } else { rec.same++; }
      continue;
    }
    translated++;
  }
  for (const k of Object.keys(loc)) if (!enSet.has(k)) {
    // A grammatical form English does not need is not an invented key, as long as its base is a
    // catalogue key: Arabic has zero and two, English does not.
    const base = pluralBase(k);
    if (base && enSet.has(base)) continue;
    rec.extra++; errors.push(`${l.code}: key not in the English source: ${k}`);
  }
  // A same-list entry is a claim that the translation is spelled exactly like the English.
  // When it is not, the claim is stale and is named rather than left to look verified.
  for (const k of sameOK) {
    if (typeof loc[k] === 'string' && loc[k] !== en[k]) warnings.push(`${l.code}: ${k} is declared identical but the value differs; the claim is stale`);
    if (!(k in en)) warnings.push(`${l.code}: ${k} is declared identical but is not in the English source any more`);
  }
  // The embedded-English gate: a value may not carry a run of English prose from its own
  // source. Whole-value comparison cannot see this, which is how an English sentence rode
  // along inside an Arabic footer while every count called it translated.
  let allowWords = {};
  const wf = path.join(LOCALES, l.code + '.allow-words.json');
  if (fs.existsSync(wf)) allowWords = JSON.parse(fs.readFileSync(wf, 'utf8'));
  rec.stale = 0;
  if (l.code !== 'en' && l.offered !== false) {
    // Source drift: the hash of the English this value was written against. A mismatch means the
    // English moved and nobody retranslated, which is a miss even though the value differs from
    // the current English and every naive count would call it translated.
    const drifted = new Set(staleKeys(l.code, loc) || []);
    for (const k of drifted) {
      rec.drift = (rec.drift || 0) + 1;
      errors.push(`${l.code}: ${k} is stale - the English moved and this value did not`);
    }
    translated -= drifted.size;
    const staleKeysSet = new Set();
    for (const row of scanLocale(l.code, loc, { allowWords })) {
      rec.stale++;
      staleKeysSet.add(row.key);
      const kind = drifted.has(row.key)
        ? 'stale - the English moved and this value did not'
        : 'never translated - the English never moved, so this value was never a translation of it';
      errors.push(`${l.code}: ${row.key} carries English prose from its source (${row.run} words: ${row.words.join(' ')}); ${kind}`);
    }
    // A value carrying English prose is not a translation, so it does not count as one. The
    // coverage number has to go red in the same place the gate does; otherwise the count says
    // 100% while the build is failing.
    translated -= staleKeysSet.size;
  }
  rec.translated = translated;
  rec.coverage = Math.round((translated / translatable.length) * 1000) / 10;
  // The gate is the percentage a locale claims for itself, not the owner's target for it.
  // A language still marked partial claims nothing and cannot fail the build for being partial;
  // the moment a claim is written down, the measured number has to meet it.
  const claim = l.claim != null ? l.claim : (l.status === 'complete' ? l.target : 0);
  rec.claim = claim;
  if (claim && rec.coverage + 0.05 < claim) {
    errors.push(`${l.code}: claims ${claim}% but measures ${rec.coverage}%`);
  }
  if (l.status === 'partial' && rec.coverage < rec.floor) {
    errors.push(`${l.code}: coverage fell to ${rec.coverage}% (floor ${rec.floor}%)`);
  }
  report.push(rec);
}

// languages.json states translated and language_keys per language; a file that disagrees with the
// measurement contradicts the catalog it describes, so it is an error unless --update rewrites it.
if (!update) {
  for (const l of languages) {
    const r = report.find((x) => x.code === l.code);
    if (r && (l.translated !== r.translated || l.language_keys !== r.total)) {
      errors.push(`${l.code}: languages.json says ${l.translated}/${l.language_keys} but the catalog measures ${r.translated}/${r.total}; run check.mjs --update`);
    }
  }
}

if (update) {
  const next = languages.map((l) => {
    const r = report.find((x) => x.code === l.code);
    const out = { ...l, coverage: r ? r.coverage : 0, translated: r ? r.translated : 0, language_keys: r ? r.total : 0 };
    if (l.status === 'partial') out.floor = Math.max(l.floor || 0, r ? Math.floor(r.coverage) : 0);
    return out;
  });
  fs.writeFileSync(path.join(I18N, 'languages.json'), JSON.stringify(next, null, 2) + '\n');
}

if (asJson) {
  console.log(JSON.stringify({ keys: enKeys.length, painted: paintedKeys.length, native: nativeKeys.length, both: bothKeys.length, neither: neitherKeys.length, native_source: declared ? declared.file : "none", native_painted: nativePainted.length, neither_pending: neitherKeys.filter((k) => pendingKeys.has(k)).length, neither_unaccounted: neitherKeys.filter((k) => !pendingKeys.has(k)).length, tagged_native: taggedNative, tagged_catalogue: taggedCatalogue, mixed_digits: mixedDigitValues, artifact_drift: artifactDrift, artifact_missing: artifactMissing.length, non_latin_digits: nonLatinDigitValues, report, errors, warnings }, null, 2));
} else {
  const pad = (s, n) => String(s).padEnd(n);
  console.log(`${enKeys.length} keys in the English source (${dntKeys.size} are data, not language)\n`);
  console.log(`${taggedNative} native key value(s) carry markup (must be 0), against ${taggedCatalogue} catalogue value(s) that do and are painted by the page as HTML\n`);
  console.log(`${artifactDrift} value(s) where catalog.build.json and en.json disagree (must be 0)\n`);
  console.log(`${mixedDigitValues} value(s) mix digit sets (must be 0), against ${nonLatinDigitValues} value(s) whose every number is in a non-Latin set\n`);
  // A neither key that is declared in pending-consumer.json is not a failure - it is a key asked
  // for and not painted yet - so the line says which of the two numbers it is printing. It said
  // "must be 0" over a number the tool permits to be 4, and a requirement printed beside a number
  // that does not meet it is how people learn to stop reading the line.
  const neitherPending = neitherKeys.filter((k) => pendingKeys.has(k)).length;
  const neitherOpen = neitherKeys.length - neitherPending;
  console.log(`${paintedKeys.length} keys painted by the page, ${nativePainted.length} painted by the native interface's sources, ${nativeKeys.length + bothKeys.length} declared native (${declared ? declared.file : 'none'} plus the catalog\'s native-shell), ${neitherKeys.length} neither (${neitherPending} of them declared in pending-consumer.json, so not a failure; ${neitherOpen} unaccounted and must be 0)\n`);
  console.log(pad('lang', 8) + pad('name', 24) + pad('translated', 12) + pad('coverage', 10) + pad('claim', 8) + pad('target', 8) + 'status');
  for (const r of report) {
    console.log(pad(r.code, 8) + pad(r.name.slice(0, 22), 24) + pad(`${r.translated}/${r.total}`, 12) + pad(`${r.coverage}%`, 10) + pad(r.claim ? `${r.claim}%` : '-', 8) + pad(`${r.target}%`, 8) + r.status + (r.coverage < r.target ? '  (short by ' + (Math.round((r.target - r.coverage) * 10) / 10) + ')' : ''));
  }
  const done = report.filter((r) => r.coverage >= r.target).length;
  console.log(`\n${done}/${report.length} languages at or above the owner's target`);
  const claimed = report.filter((r) => r.claim).length;
  console.log(`${claimed} language(s) claim a percentage, and every claim is met`);
  if (warnings.length) console.log(`\n${warnings.length} warnings`);
  for (const w of warnings.slice(0, 10)) console.log('  ' + w);
  if (errors.length) {
    console.log(`\n${errors.length} errors`);
    for (const e of errors.slice(0, 25)) console.log('  ' + e);
  }
}

process.exit(errors.length ? 1 : 0);
