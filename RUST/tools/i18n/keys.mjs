// Key derivation shared by the extractor and the checker. Keys come from the English
// source text so the catalog stays readable: "Cancel" -> t.cancel.
'use strict';

// Strips placeholders, markup and entities so a slug is made of words, not syntax.
export function slugSource(text) {
  return text
    .replace(/\{\d+\}/g, ' ')
    .replace(/<[^>]*>/g, ' ')
    .replace(/&[a-z#0-9]+;/gi, ' ')
    .replace(/[\u200e\u200f\u2066-\u2069]/g, '');
}

export function slug(text) {
  const base = slugSource(text)
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[\u2018\u2019]/g, "'")
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
  const cut = base.slice(0, 48).replace(/-+$/g, '');
  if (cut) return cut;
  // nothing but punctuation, numbers or symbols: fall back to a stable hash
  let h = 0;
  for (const ch of text) h = (h * 31 + ch.codePointAt(0)) >>> 0;
  return 'msg-' + h.toString(16).padStart(6, '0').slice(-6);
}

// Assigns keys to a list of distinct English strings, in first-seen order.
export function assignKeys(texts) {
  const map = new Map();
  const used = new Map();
  for (const text of texts) {
    if (map.has(text)) continue;
    const base = 't.' + slug(text);
    let key = base;
    if (used.has(key)) {
      let n = used.get(key) + 1;
      while (used.has(base + '-' + n)) n++;
      key = base + '-' + n;
      used.set(base, n);
    }
    used.set(key, 1);
    map.set(text, key);
  }
  return map;
}
