// One-off: move the last two hard-coded bilingual tables in bridge-real.js into the catalog.
// Both tables picked between Arabic and English at runtime, so the extractor never saw them
// as translatable strings and every other language showed English there.
'use strict';
import fs from 'node:fs';
import os from 'node:os';

import { WEB, LOCALES } from './paths.mjs';
const file = WEB + '/bridge-real.js';
let src = fs.readFileSync(file, 'utf8');

const KEY = {
  torrent: 't.msg-torrent-engine',
  ytdlp: 't.msg-ytdlp',
  scheduler: 't.msg-scheduler-write',
  settings: 't.msg-settings-read',
  feedback: 't.msg-feedback-backend',
  native: 't.msg-native-dialogs',
  packs: 't.msg-packs-desktop',
  'engine-write': 't.msg-engine-write',
  bridge: 't.msg-bridge-native',
  generic: 't.msg-no-rpc',
  offline: 't.msg-engine-offline'
};
const EMPTY_KEY = {
  active: 't.empty-active',
  queue: 't.empty-queue',
  cats: 't.empty-cats',
  chart: 't.empty-chart',
  feeds: 't.empty-feeds',
  rules: 't.empty-rules',
  conns: 't.empty-conns'
};

const en = {}, ar = {};

const msgBlock = src.match(/var MSG = \{[\s\S]*?\n\};/);
if (!msgBlock) throw new Error('MSG block not found');
for (const m of msgBlock[0].matchAll(/(?:^|\n)\s*"?([\w-]+)"?:\s*\{ ar:"([^"]*)", en:"([^"]*)" \}/g)) {
  en[KEY[m[1]]] = m[3];
  ar[KEY[m[1]]] = m[2];
}

const arBlock = src.match(/var EMPTY_AR = \{[\s\S]*?\n\};/);
const enBlock = src.match(/var EMPTY_EN = \{[\s\S]*?\n\};/);
if (!arBlock || !enBlock) throw new Error('EMPTY blocks not found');
const pick = (block) => {
  const out = {};
  for (const m of block[0].matchAll(/(\w+): "([^"]*)"/g)) out[m[1]] = m[2];
  return out;
};
const arEmpty = pick(arBlock);
const enEmpty = pick(enBlock);
for (const k of Object.keys(EMPTY_KEY)) {
  en[EMPTY_KEY[k]] = enEmpty[k];
  ar[EMPTY_KEY[k]] = arEmpty[k];
}

const obj = (map, indent) => '{\n' + Object.entries(map)
  .map(([k, v]) => indent + (/^[A-Za-z_$][\w$]*$/.test(k) ? k : JSON.stringify(k)) + ': ' + JSON.stringify(v))
  .join(',\n') + '\n}';

const msgRepl = 'var MSG = ' + obj(KEY, '  ') + ';\nfunction msg(key){ return T(MSG[key]||MSG.generic); }';
const before = src.length;
src = src.replace(/var MSG = \{[\s\S]*?\n\};\nfunction msg\(key\)\{[^}]*\}/, () => msgRepl);
src = src.replace(/var EMPTY_AR = \{[\s\S]*?\n\};\nvar EMPTY_EN = \{[\s\S]*?\n\};/, () => 'var EMPTY_KEY = ' + obj(EMPTY_KEY, '  ') + ';');
src = src.replace('d.textContent = (isAr() ? EMPTY_AR : EMPTY_EN)[key] || "";', 'd.textContent = T(EMPTY_KEY[key]) || "";');
if (src.includes('EMPTY_AR') || src.includes('EMPTY_EN')) throw new Error('EMPTY_AR/EMPTY_EN still referenced');
fs.writeFileSync(file, src);

const add = (code, values) => {
  const p = path.join(LOCALES, code + '.json');
  const loc = JSON.parse(fs.readFileSync(p, 'utf8'));
  let n = 0;
  for (const [k, v] of Object.entries(values)) if (v) { loc[k] = v; n++; }
  fs.writeFileSync(p, JSON.stringify(loc, null, 1) + '\n');
  return n;
};
console.log('bridge-real.js', before, '->', src.length, 'bytes');
console.log('en added', add('en', en), 'ar added', add('ar', ar));
fs.writeFileSync(os.tmpdir() + '/new-keys.json', JSON.stringify(en, null, 1));
for (const [k, v] of Object.entries(en)) console.log(k + '|' + v);
