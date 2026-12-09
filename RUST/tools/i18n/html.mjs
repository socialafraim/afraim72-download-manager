// Tokenizer for the AFRAIM72 web kit markup. No dependencies.
// Splits an HTML string into tags / text / comments with source offsets, and
// exposes an element tree so the i18n extractor can decide where each string lives.
'use strict';

const VOID = new Set([
  'area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta',
  'param', 'source', 'track', 'wbr',
]);

function tokenize(html) {
  const toks = [];
  let i = 0;
  const n = html.length;
  while (i < n) {
    if (html.startsWith('<!--', i)) {
      const end = html.indexOf('-->', i + 4);
      const stop = end < 0 ? n : end + 3;
      toks.push({ type: 'comment', start: i, end: stop, raw: html.slice(i, stop) });
      i = stop;
    } else if (html[i] === '<') {
      if (html.startsWith('<![CDATA[', i)) {
        const end = html.indexOf(']]>', i);
        const stop = end < 0 ? n : end + 3;
        toks.push({ type: 'comment', start: i, end: stop, raw: html.slice(i, stop) });
        i = stop;
      } else if (html.startsWith('<!', i) || html.startsWith('<?', i)) {
        const end = html.indexOf('>', i);
        const stop = end < 0 ? n : end + 1;
        toks.push({ type: 'comment', start: i, end: stop, raw: html.slice(i, stop) });
        i = stop;
      } else {
        // find the end of the tag, respecting quoted attribute values
        let j = i + 1;
        let quote = null;
        while (j < n) {
          const c = html[j];
          if (quote) {
            if (c === quote) quote = null;
          } else if (c === '"' || c === "'") {
            quote = c;
          } else if (c === '>') {
            break;
          }
          j++;
        }
        const stop = j < n ? j + 1 : n;
        const raw = html.slice(i, stop);
        const closing = /^<\s*\//.test(raw);
        const m = raw.match(/^<\s*\/?\s*([a-zA-Z0-9:-]+)/);
        const name = m ? m[1].toLowerCase() : '';
        const selfClosing = /\/\s*>$/.test(raw);
        toks.push({ type: 'tag', start: i, end: stop, raw, name, closing, selfClosing });
        i = stop;
      }
    } else {
      const next = html.indexOf('<', i);
      const stop = next < 0 ? n : next;
      toks.push({ type: 'text', start: i, end: stop, raw: html.slice(i, stop) });
      i = stop;
    }
  }
  return toks;
}

const RAW_TEXT = new Set(['script', 'style', 'textarea', 'title']);

function buildTree(html) {
  const toks = tokenize(html);
  const root = { name: '#root', attrs: '', children: [], parent: null, open: -1, close: -1, innerStart: 0, innerEnd: html.length };
  const stack = [root];
  for (const t of toks) {
    const top = stack[stack.length - 1];
    if (t.type === 'text' || t.type === 'comment') {
      top.children.push(t);
      continue;
    }
    if (!t.closing) {
      const el = {
        name: t.name,
        attrs: t.raw,
        open: t.start,
        openEnd: t.end,
        close: -1,
        innerStart: t.end,
        innerEnd: -1,
        children: [],
        parent: top,
        selfClosing: t.selfClosing,
        rawText: RAW_TEXT.has(t.name),
      };
      top.children.push(el);
      if (!t.selfClosing && !VOID.has(t.name)) stack.push(el);
      else {
        el.innerEnd = t.end;
        el.close = t.end;
      }
    } else {
      // pop to matching element
      let k = stack.length - 1;
      while (k > 0 && stack[k].name !== t.name) k--;
      if (k > 0) {
        const el = stack[k];
        el.close = t.start;
        el.innerEnd = t.start;
        el.closeEnd = t.end;
        stack.length = k;
      }
    }
  }
  for (const el of stack) {
    if (el.innerEnd < 0) el.innerEnd = html.length;
  }
  return root;
}

function walk(node, fn) {
  for (const c of node.children) {
    if (c.type === 'tag' || c.name) {
      if (c.name) {
        fn(c);
        walk(c, fn);
      }
    }
  }
}

function innerHtml(html, el) {
  return html.slice(el.innerStart, el.innerEnd);
}

function textOf(html, el) {
  return innerHtml(html, el).replace(/<[^>]*>/g, '');
}

export { tokenize, buildTree, walk, innerHtml, textOf, VOID, RAW_TEXT };
