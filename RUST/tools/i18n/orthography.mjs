// Orthography gate: the class of Arabic error that key counts cannot see.
//
// A coverage gate answers "does this key have a value". It cannot see a value
// that is present, counted and wrong: a stripped hamza (الاصدار for الإصدار),
// or one word written two ways inside the same pack.
//
// Two checks, both data-driven so they do not need a dictionary:
//
//   two-spellings   a word that appears in more than one surface form in the
//                   same pack after hamza folding (أإآ -> ا). Homographs such
//                   as أبدا ("never") and ابدأ ("start!") are legitimate and
//                   must be named in orthography-allow.json with a reason.
//   bare-alif       a word on the hamza-required list below that appears only
//                   in its hamza-less form in a pack. The list is deliberately
//                   short and boring: it holds words that are common in this
//                   catalogue and genuinely take أ/إ/آ.
//
// What it does not do: judge grammar, word order or whether a translation is
// right. It only reports spelling shapes it can prove from the pack itself.
//
// usage: node orthography.mjs [--json] [--lang=ar] [--all]
//   default   the fourteen offered locales
//   --all     every locale file that carries values
//   --lang=   one locale
// exit 1 when a finding is not named in orthography-allow.json.

'use strict';

import fs from 'node:fs';
import path from 'node:path';

import { I18N, LOCALES } from './paths.mjs';

const args = process.argv.slice(2);
const asJson = args.includes('--json');
const all = args.includes('--all');
const only = (args.find((a) => a.startsWith('--lang=')) || '').split('=')[1];

const HAMZA = { '\u0623': '\u0627', '\u0625': '\u0627', '\u0622': '\u0627' };
const fold = (w) => w.replace(/[\u0623\u0625\u0622]/g, '\u0627');

// Words this catalogue uses that require a hamza. Each entry is the WRONG
// (hamza-less) form; a pack carrying it and never the right form is reported.
const REQUIRED = [
  'الاصدار', 'الاعدادات', 'الاضافة', 'الاضافه', 'الالغاء', 'الاشعارات', 'الاشعار',
  'الامان', 'الاول', 'الاخير', 'الاصلي', 'الاسود', 'الايضاح', 'الاكمال',
  'الادخال', 'الادوات', 'الامر', 'الايقاف', 'الاثر', 'الاصلاح', 'الانشاء',
  'الاجهزة', 'الاداء', 'الاكثر', 'الاقل', 'الافضل', 'الاملاء',
];

const allowFile = path.join(I18N, 'orthography-allow.json'); // beside languages.json, with the packs it describes
const allow = fs.existsSync(allowFile) ? JSON.parse(fs.readFileSync(allowFile, 'utf8')) : {};
const allowed = (code, word) => Object.prototype.hasOwnProperty.call(allow, word)
  && Array.isArray(allow[word].locales) && allow[word].locales.includes(code);

const tokens = (value) => {
  const text = String(value).replace(/<[^>]*>/g, ' ').replace(/\{[^}]*\}/g, ' ');
  return text.match(/[\u0621-\u064A\u0670-\u06D3]+/g) || [];
};

const languages = JSON.parse(fs.readFileSync(path.join(I18N, 'languages.json'), 'utf8'));
const codes = only
  ? [only]
  : languages.filter((l) => l.code !== 'en' && (all || l.offered !== false)).map((l) => l.code);

const findings = [];
for (const code of codes) {
  const file = path.join(LOCALES, code + '.json');
  if (!fs.existsSync(file)) continue;
  const loc = JSON.parse(fs.readFileSync(file, 'utf8'));

  const groups = new Map();
  const seen = new Set();
  for (const [key, value] of Object.entries(loc)) {
    if (typeof value !== 'string') continue;
    for (const w of tokens(value)) {
      seen.add(w);
      const f = fold(w);
      if (!groups.has(f)) groups.set(f, new Map());
      const forms = groups.get(f);
      if (!forms.has(w)) forms.set(w, []);
      if (forms.get(w).length < 3) forms.get(w).push(key);
    }
  }

  for (const [, forms] of groups) {
    if (forms.size < 2) continue;
    const words = [...forms.keys()];
    if (words.every((w) => allowed(code, w))) continue;
    findings.push({
      code, kind: 'two-spellings', word: fold(words[0]),
      forms: words.map((w) => ({ form: w, keys: forms.get(w) })),
    });
  }

  for (const bad of REQUIRED) {
    if (!seen.has(bad)) continue;
    const good = bad.replace(/^الا/, '\u0627\u0644\u0625');
    if (seen.has(good) || allowed(code, bad)) continue;
    findings.push({ code, kind: 'bare-alif', word: bad, keys: [...seen].includes(bad) ? [] : [] });
  }
}

if (asJson) {
  console.log(JSON.stringify({ languages: codes.length, findings }, null, 2));
} else {
  console.log(`orthography gate: ${codes.length} locale(s), ${findings.length} finding(s)`);
  for (const f of findings) {
    if (f.kind === 'two-spellings') {
      console.log(`  ${f.code}: "${f.word}" is written ${f.forms.length} ways - `
        + f.forms.map((x) => `"${x.form}" (${x.keys.length}, e.g. ${x.keys[0]})`).join(', '));
    } else {
      console.log(`  ${f.code}: "${f.word}" has no hamza and the pack never writes it with one`);
    }
  }
  if (findings.length) console.log('\nName a legitimate homograph in orthography-allow.json with a reason, or fix the value.');
}

process.exit(findings.length ? 1 : 0);
