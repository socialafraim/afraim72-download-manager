// Which catalog strings are data, not language: sizes, speeds, versions, file names,
// hashes, unit-only labels, proper names of the demo content. Translating them is wrong,
// so they are excluded from the coverage denominator instead of being counted as missing.
'use strict';

import fs from 'node:fs';
import path from 'node:path';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const extraPath = path.join(WEB, 'i18n', 'dnt.json');
let extra = [];
try { extra = JSON.parse(fs.readFileSync(extraPath, 'utf8')); } catch (e) { extra = []; }
try {
  const allow = JSON.parse(fs.readFileSync(path.join(WEB, 'i18n', 'allow-english.json'), 'utf8'));
  for (const k of Object.keys(allow.strings || {})) extra.push(k);
} catch (e) { /* no allow-list yet */ }
const EXTRA = new Set(extra);

const UNIT = /^[\d.,:\s/+-]*\s?(B|KB|KiB|MB|MiB|GB|GiB|TB|TiB|PB|%|s|ms|h|min|m|k|M|G|fps|kbps|Mbps|MB\/s|KiB\/s|GB\/s|p|K|k)$/i;

export function isDNT(key, text) {
  if (EXTRA.has(key)) return true;
  const t = String(text).trim();
  if (!t) return true;
  if (!/\p{L}/u.test(t)) return true;                       // "1.20", "···", "—"
  // numbers + a unit, nothing else: "1.20 GiB", "8 h", "18.2 MB/s", "25 MB/s cap"
  if (UNIT.test(t)) return true;
  if (/^[\d.,:\s/+-]*\s?(B|KB|KiB|MB|MiB|GB|GiB|TB|TiB|%|s|h|min|MB\/s|KiB\/s)(\s(cap|used|free|of)\b.*)?$/i.test(t)) return true;
  // resolution / quality tags
  if (/^\d{3,4}p$/.test(t) || /^\dK$/.test(t) || t === '3D') return true;
  if (/^\d{3,4}p\s·\s(MP4|MKV|WEBM)$/i.test(t)) return true;
  // file names and paths
  if (/^[\w.\-\\/: ]{1,80}\.(zip|pdf|exe|tar|gz|mp4|mp3|m4a|torrent|json|log|md|ps1|bat|msi|iso|bin|txt|docx|xlsx|png|jpg)$/i.test(t)) return true;
  if (/^[A-Z]:\\/.test(t)) return true;
  // hashes, ids, versions
  if (/^[0-9a-f]{16,}$/i.test(t)) return true;
  if (/^v?\d+(\.\d+)+$/.test(t)) return true;
  if (/^Connector \d+(\.\d+)*$/.test(t)) return true;
  // two-letter language chips and the "ar · en" pair
  if (/^[A-Z]{2}$/.test(t)) return true;
  if (/^[a-z]{2,3}(-[A-Za-z]{2,4})?\s·\s[a-z]{2,3}$/.test(t)) return true;
  // digits and arrows only, plus a one-letter unit: "1→2→4→8→16→30 s"
  const stripped = t.replace(/[\d\s.,:;%·→/+-]/g, '');
  if (stripped.length <= 2 && /^[A-Za-z]*$/.test(stripped)) return true;
  return false;
}
