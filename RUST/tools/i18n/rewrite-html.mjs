// Rewrites the markup of RUST/web/index.html so every user-visible string is a catalog
// key: text nodes get data-i18n, mixed content gets data-i18n-html, translatable
// attributes get data-i18n-attr, and the inline text is removed (English lives in
// i18n/locales/en.json, never twice).
'use strict';

import { buildTree, walk } from './html.mjs';
import { assignKeys } from './keys.mjs';

const SAFE = new Set(['b', 'strong', 'i', 'em', 'small', 'span', 'code', 'br', 'a', 'sup', 'sub', 'u', 'kbd', 'mark', 's', 'abbr', 'cite', 'q', 'time', 'wbr']);
const SKIP = new Set(['script', 'style', 'svg', 'template']);
const ATTRS = ['title', 'placeholder', 'aria-label', 'alt', 'data-toast'];

const NAMED = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0', mdash: '\u2014', ndash: '\u2013', hellip: '\u2026', times: '\u00d7', rarr: '\u2192', larr: '\u2190', bull: '\u2022', middot: '\u00b7', laquo: '\u00ab', raquo: '\u00bb', copy: '\u00a9', reg: '\u00ae', deg: '\u00b0', check: '\u2713', le: '\u2264', ge: '\u2265' };

export function decodeEntities(s) {
  return s.replace(/&(#x?[0-9a-fA-F]+|[a-zA-Z]+);/g, (m, body) => {
    if (body[0] === '#') {
      const code = body[1] === 'x' || body[1] === 'X' ? parseInt(body.slice(2), 16) : parseInt(body.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : m;
    }
    return Object.prototype.hasOwnProperty.call(NAMED, body) ? NAMED[body] : m;
  });
}

const hasLetter = (s) => /\p{L}/u.test(s);
const escHtml = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

function childEls(el) {
  return el.children.filter((c) => c.name);
}
function safeChild(el) {
  if (!SAFE.has(el.name)) return false;
  if (/\s(id|data-[a-z-]+|on[a-z]+)\s*=/i.test(el.attrs)) return false;
  return childEls(el).every(safeChild);
}
function insideSkip(el) {
  let p = el.parent;
  while (p) {
    if (p.name && SKIP.has(p.name)) return true;
    p = p.parent;
  }
  return false;
}

// Attributes of an open tag, with absolute value offsets.
function parseAttrs(raw, base) {
  const out = [];
  const nameEnd = raw.search(/[\s/>]/);
  const body = raw.slice(nameEnd > 0 ? nameEnd : 0);
  const offset = base + (nameEnd > 0 ? nameEnd : 0);
  const re = /([a-zA-Z_:][-a-zA-Z0-9_:.]*)(\s*=\s*)("([^"]*)"|'([^']*)'|([^\s"'>]+))?/g;
  let m;
  while ((m = re.exec(body))) {
    const name = m[1].toLowerCase();
    const quote = m[4] !== undefined ? '"' : m[5] !== undefined ? "'" : '';
    const value = m[4] ?? m[5] ?? m[6] ?? '';
    const vStart = offset + m.index + m[0].indexOf(m[2]) + m[2].length;
    out.push({ name, value, start: offset + m.index, end: offset + m.index + m[0].length, quote });
  }
  return out;
}

// Returns {sites, entries} — sites describe every rewrite, entries the English strings.
export function collectSites(html) {
  const bodyStart = html.indexOf('<body');
  const scriptStart = html.indexOf('<script', bodyStart);
  const region = html.slice(bodyStart, scriptStart);
  const tree = buildTree(region);
  const sites = [];
  const abs = (o) => bodyStart + o;

  walk(tree, (el) => {
    if (insideSkip(el)) return;
    if (/\sdata-i18n(-html|-attr)?\s*=/.test(el.attrs)) return;
    const kids = el.children.filter((c) => c.type !== 'comment');
    const elKids = kids.filter((c) => c.name);
    const textKids = kids.filter((c) => !c.name);
    if (!hasLetter(textKids.map((c) => c.raw).join(''))) return;

    if (elKids.length === 0) {
      const en = decodeEntities(html.slice(abs(el.innerStart), abs(el.innerEnd))).trim();
      if (!hasLetter(en)) return;
      sites.push({ kind: 'text', en, start: abs(el.innerStart), end: abs(el.innerEnd), attrAt: abs(el.openEnd) - 1 });
    } else if (elKids.every(safeChild)) {
      const en = html.slice(abs(el.innerStart), abs(el.innerEnd)).trim().replace(/\s+/g, ' ');
      if (!hasLetter(decodeEntities(en.replace(/<[^>]*>/g, '')))) return;
      sites.push({ kind: 'html', en, start: abs(el.innerStart), end: abs(el.innerEnd), attrAt: abs(el.openEnd) - 1 });
    } else {
      for (const t of textKids) {
        const en = decodeEntities(t.raw).trim();
        if (!hasLetter(en)) continue;
        sites.push({ kind: 'wrap', en, start: abs(t.start), end: abs(t.end), lead: /^\s*/.exec(t.raw)[0], trail: /\s*$/.exec(t.raw)[0] });
      }
    }
  });

  walk(tree, (el) => {
    if (insideSkip(el)) return;
    if (/\sdata-i18n(-html|-attr)?\s*=/.test(el.attrs)) return;
    const attrs = parseAttrs(el.attrs, abs(el.open));
    const found = [];
    for (const a of attrs) {
      if (!ATTRS.includes(a.name)) continue;
      const en = decodeEntities(a.value).trim();
      if (!hasLetter(en)) continue;
      found.push({ name: a.name, en, start: a.start, end: a.end });
    }
    if (found.length) sites.push({ kind: 'attr', en: found.map((f) => f.name).join('|'), attrs: found, attrAt: abs(el.openEnd) - 1 });
  });

  // stable document order
  sites.sort((a, b) => a.start - b.start);
  return { sites, bodyStart, scriptStart, region };
}

export function sitesToEdits(sites, keyOf) {
  const edits = [];
  for (const s of sites) {
    if (s.kind === 'text') {
      edits.push({ start: s.start, end: s.end, text: '' });
      edits.push({ at: s.attrAt, insert: ` data-i18n="${keyOf(s.en)}"` });
    } else if (s.kind === 'html') {
      edits.push({ start: s.start, end: s.end, text: '' });
      edits.push({ at: s.attrAt, insert: ` data-i18n-html="${keyOf(s.en)}"` });
    } else if (s.kind === 'wrap') {
      edits.push({ start: s.start, end: s.end, text: `${s.lead}<span data-i18n="${keyOf(s.en)}">${escHtml(s.en)}</span>${s.trail}` });
    } else if (s.kind === 'attr') {
      for (const a of s.attrs) edits.push({ start: a.start, end: a.end, text: '' });
      const spec = s.attrs.map((a) => `${a.name}:${keyOf(a.en)}`).join(';');
      edits.push({ at: s.attrAt, insert: ` data-i18n-attr="${spec}"` });
    }
  }
  return edits;
}

// Applies every edit in one pass, highest offset first so offsets stay valid.
export function applyEdits(text, edits, skipped) {
  const sorted = [...edits].sort((a, b) => (b.at ?? b.start) - (a.at ?? a.start));
  let out = text;
  let limit = text.length;
  for (const e of sorted) {
    if (!Number.isFinite(e.at ?? e.start) || !Number.isFinite(e.at ?? e.end)) throw new Error('bad edit offsets');
    const pos = e.at ?? e.start;
    const end = e.at ?? e.end;
    if (end > limit) { if (skipped) skipped.push(e); continue; }
    if (e.at !== undefined) out = out.slice(0, e.at) + e.insert + out.slice(e.at);
    else out = out.slice(0, e.start) + e.text + out.slice(e.end);
    limit = pos;
  }
  return out;
}

export { ATTRS, SAFE, SKIP, hasLetter, insideSkip, childEls, safeChild, escHtml };
