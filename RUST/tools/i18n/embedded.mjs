// Embedded-English gate: a locale value may not carry a run of English words from its own source.
//   node embedded.mjs                 report every row; exit 1 on any violation
//   node embedded.mjs --json          machine-readable
//   node embedded.mjs --run 4         longer run (default 3)
//
// Why whole-value gates miss this: a translator may glue the English sentence onto the
// translation ("<ar> · Settings are not saved yet: ..."). The value then differs from the
// English value, so every count that asks "is it different from English?" calls it translated
// while the user reads an English sentence. This gate asks the question the user's eye asks:
// does the value contain the English text, in order?
//
// A run is exempt when every word in it is a word that is correct in that language, listed with
// a reason in locales/<code>.allow-words.json ({"word": "why"}), the same place and the same
// spirit as the same-list reasons. A run is also exempt when the key is allow-listed: a command,
// URL, path or hash is supposed to stay as it is.
'use strict';

import fs from 'node:fs';
import path from 'node:path';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const LOCALES = path.join(I18N, 'locales');
const args = process.argv.slice(2);
const asJson = args.includes('--json');
const RUN = Number((args[args.indexOf('--run') + 1]) || 0) || 3;

const en = JSON.parse(fs.readFileSync(path.join(LOCALES, 'en.json'), 'utf8'));
const languages = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
const allow = new Set(Object.keys(JSON.parse(fs.readFileSync(path.join(I18N, 'allow-english.json'), 'utf8')).strings));

const TECH = /:\/\/|\\\\|--|\{\d+\}|\.(exe|bat|zip|rar|7z|mp4|mkv|webm|mov|mp3|flac|m4a|pdf|docx|epub|xml|rss|json|js|css|html)\b|\b[A-Z]:\\|@[a-z0-9.-]+\.[a-z]{2,}|^[0-9a-f]{16,}$|^\S+$/i;
// Only prose words count. A word written with a capital inside it, a digit, or glued to
// punctuation (Accept-Ranges, ETag, motw, afraim72, urn:btih) is a token the product keeps in
// Latin script in every language, and a run of tokens is not a sentence.
const proseWords = (s) => {
  const out = [];
  const text = String(s).replace(/<[^>]*>/g, ' ');
  for (const m of text.matchAll(/(^|[\s(\[])([a-z][a-z']{2,})(?=[\s.,;:!?)\]]|$)/g)) out.push(m[2].toLowerCase());
  return out;
};
const words = (s) => (String(s).replace(/<[^>]*>/g, ' ').toLowerCase().match(/[a-z][a-z']{2,}/g) || []);

export function scanLocale(code, loc, opts = {}) {
  const run = opts.run || RUN;
  const allowed = opts.allow || allow;
  const words_ok = new Set(Object.keys(opts.allowWords || {}));
  const rows = [];
  for (const [k, v] of Object.entries(loc)) {
    if (typeof v !== 'string' || typeof en[k] !== 'string') continue;
    if (allowed.has(k)) continue;
    if (TECH.test(en[k])) continue;
    const ew = proseWords(en[k]);
    const lw = words(v);
    if (ew.length < run || !lw.length) continue;
    let best = 0, at = -1;
    for (let i = 0; i < lw.length; i++) {
      for (let j = 0; j < ew.length; j++) {
        let n = 0;
        while (i + n < lw.length && j + n < ew.length && lw[i + n] === ew[j + n]) n++;
        if (n > best) { best = n; at = i; }
      }
    }
    if (best < run) continue;
    const hit = lw.slice(at, at + best);
    if (hit.every((w) => words_ok.has(w))) continue;
    rows.push({ code, key: k, run: best, words: hit, en: en[k].slice(0, 90), value: v.slice(0, 110) });
  }
  return rows;
}


// ---- the allow-list is where an excuse can hide a sentence, so it gets its own audit.
// Every entry names a narrow category, and a value that reads as prose cannot be any of them.
export const ALLOW_CATEGORIES = ['brand', 'key', 'unit', 'ext', 'scheme', 'code'];
const URLISH = /\S*:\/\/\S*|\S*\\\S*|[\w.-]+\.(exe|bat|zip|rar|7z|mp4|mkv|webm|mov|mp3|flac|m4a|pdf|docx|epub|xml|rss|json)\b|\b[A-Z]:\\\S*|\{[0-9]+\}|\b[0-9a-f]{16,}\b/g;
export function allowProblems(doc) {
  const out = [];
  for (const [k, v] of Object.entries(doc.strings || {})) {
    const en = String(v.en || '');
    if (!v.category) { out.push(`${k}: allow-listed with no category`); continue; }
    if (!ALLOW_CATEGORIES.includes(v.category)) out.push(`${k}: category "${v.category}" is not one of ${ALLOW_CATEGORIES.join(', ')}`);
    const stripped = en.replace(URLISH, ' ').replace(/<[^>]*>/g, ' ');
    const ws = (stripped.match(/(^|[\s(\[])([a-z][a-z']{2,})(?=[\s.,;:!?)\]]|$)/g) || []);
    const endsStop = /\.\s*$/.test(stripped.trim());
    if (ws.length >= 4 || (ws.length >= 3 && endsStop)) out.push(`${k}: allow-listed value reads as a sentence (${ws.length} words): ${en.slice(0, 70)}`);
  }
  return out;
}

function main() {
  const all = [];
  const per = [];
  for (const l of languages) {
    if (l.offered === false) continue;
    if (l.code === 'en') continue;
    const file = path.join(LOCALES, l.code + '.json');
    if (!fs.existsSync(file)) continue;
    const loc = JSON.parse(fs.readFileSync(file, 'utf8'));
    let allowWords = {};
    const wf = path.join(LOCALES, l.code + '.allow-words.json');
    if (fs.existsSync(wf)) allowWords = JSON.parse(fs.readFileSync(wf, 'utf8'));
    const rows = scanLocale(l.code, loc, { allowWords });
    // Identical to English and not allow-listed: the worst case, because it reads as English
    // and every count that only asks "does the file have the key" calls it translated.
    let same = 0;
    try {
      const raw = JSON.parse(fs.readFileSync(path.join(LOCALES, l.code + '.same.json'), 'utf8'));
      const listed = new Set(Array.isArray(raw) ? raw : Object.keys(raw));
      for (const [k, v] of Object.entries(loc)) {
        if (v === en[k] && !listed.has(k) && !allow.has(k)) same++;
      }
    } catch (e) {
      // no same-list file: nothing is excused, so every identical value is a miss
      for (const [k, v] of Object.entries(loc)) if (v === en[k] && !allow.has(k)) same++;
    }
    per.push({ code: l.code, rows: rows.length, identical_unlisted: same });
    all.push(...rows);
  }
  if (asJson) {
    console.log(JSON.stringify({ run: RUN, total: all.length, per, rows: all }, null, 2));
  } else {
    const pad = (s, n) => String(s).padEnd(n);
    console.log(`embedded-English gate, run length ${RUN}\n`);
    console.log(pad('lang', 8) + pad('stale runs', 12) + 'identical to English, not allow-listed');
    for (const p of per) console.log(pad(p.code, 8) + pad(p.rows, 12) + p.identical_unlisted);
    console.log(`\n${all.length} row(s) across ${per.filter((p) => p.rows).length} language(s)`);
    for (const r of all.slice(0, 20)) console.log(`  ${r.code} ${r.key} [${r.run}: ${r.words.join(' ')}]`);
  }
  process.exit(all.length ? 1 : 0);
}

if (process.argv[1] && process.argv[1].endsWith('embedded.mjs')) main();
