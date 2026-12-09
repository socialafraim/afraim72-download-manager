// Finds the places in the kit's JavaScript where a string reaches the screen, turns each
// expression into a parameterised catalog key, and reports the rewrite.
//
// A "text sink" is an assignment or call whose argument is rendered: textContent,
// innerText, innerHTML, toast(), title, placeholder, confirm(), alert(),
// setAttribute('title'|'aria-label'|'placeholder', ...). An expression already wrapped in
// T(...) is left alone, which is what makes check mode work: rewrite the sources once and
// the next run finds nothing left to do.
'use strict';

const SINKS = [
  { re: /\.(?:textContent|innerText)\s*=\s*/g, kind: 'textContent', call: false },
  { re: /\.innerHTML\s*=\s*/g, kind: 'innerHTML', call: false },
  { re: /\btoast\s*\(/g, kind: 'toast', call: true },
  { re: /\.title\s*=\s*/g, kind: 'title', call: false },
  { re: /\.placeholder\s*=\s*/g, kind: 'placeholder', call: false },
  { re: /\bconfirm\s*\(/g, kind: 'confirm', call: true },
  { re: /\balert\s*\(/g, kind: 'alert', call: true },
  { re: /\.setAttribute\s*\(\s*["'](?:title|aria-label|placeholder)["']\s*,\s*/g, kind: 'setAttribute', call: true },
];

function skipString(src, i) {
  const q = src[i];
  i++;
  while (i < src.length) {
    if (src[i] === '\\') { i += 2; continue; }
    if (src[i] === q) return i + 1;
    i++;
  }
  return i;
}

// src[i] === '`'; returns the offset just past the closing backtick.
function skipTemplate(src, i) {
  i++;
  while (i < src.length) {
    const c = src[i];
    if (c === '\\') { i += 2; continue; }
    if (c === '`') return i + 1;
    if (c === '$' && src[i + 1] === '{') {
      i = skipBraced(src, i + 2);
      continue;
    }
    i++;
  }
  return i;
}

// src[i] is just past an opening '{'; returns the offset just past its matching '}'.
function skipBraced(src, i) {
  let depth = 1;
  while (i < src.length && depth > 0) {
    const c = src[i];
    if (c === '"' || c === "'") { i = skipString(src, i); continue; }
    if (c === '`') { i = skipTemplate(src, i); continue; }
    if (c === '{') depth++;
    else if (c === '}') depth--;
    i++;
  }
  return i;
}

function skipComment(src, i) {
  if (src[i] === '/' && src[i + 1] === '/') {
    const nl = src.indexOf('\n', i);
    return nl < 0 ? src.length : nl + 1;
  }
  if (src[i] === '/' && src[i + 1] === '*') {
    const e = src.indexOf('*/', i + 2);
    return e < 0 ? src.length : e + 2;
  }
  return i;
}

function exprEnd(src, pos, isCall) {
  let i = pos;
  let depth = 0;
  while (i < src.length) {
    const c = src[i];
    if (c === '"' || c === "'") { i = skipString(src, i); continue; }
    if (c === '`') { i = skipTemplate(src, i); continue; }
    if (c === '/' && (src[i + 1] === '/' || src[i + 1] === '*')) { i = skipComment(src, i); continue; }
    if (c === '(' || c === '[' || c === '{') { depth++; i++; continue; }
    if (c === ')' || c === ']' || c === '}') {
      if (depth === 0) return i;
      depth--;
      i++;
      continue;
    }
    if (depth === 0 && c === ';') return i;
    if (depth === 0 && isCall && c === ',') return i;
    i++;
  }
  return i;
}

function findTop(expr, ops) {
  let depth = 0;
  for (let i = 0; i < expr.length; i++) {
    const c = expr[i];
    if (c === '"' || c === "'") { i = skipString(expr, i) - 1; continue; }
    if (c === '`') { i = skipTemplate(expr, i) - 1; continue; }
    if (c === '(' || c === '[' || c === '{') { depth++; continue; }
    if (c === ')' || c === ']' || c === '}') { depth--; continue; }
    if (depth !== 0) continue;
    let hit = false;
    for (const op of ops) {
      if (expr.startsWith(op, i)) {
        if (op === '?' && (expr[i + 1] === '?' || expr[i + 1] === '.')) continue;
        hit = true;
        break;
      }
    }
    if (hit) return i;
  }
  return -1;
}

function splitTop(expr, op) {
  const parts = [];
  let depth = 0;
  let last = 0;
  for (let i = 0; i < expr.length; i++) {
    const c = expr[i];
    if (c === '"' || c === "'") { i = skipString(expr, i) - 1; continue; }
    if (c === '`') { i = skipTemplate(expr, i) - 1; continue; }
    if (c === '(' || c === '[' || c === '{') { depth++; continue; }
    if (c === ')' || c === ']' || c === '}') { depth--; continue; }
    if (depth === 0 && c === op) {
      parts.push(expr.slice(last, i));
      last = i + 1;
    }
  }
  parts.push(expr.slice(last));
  return parts;
}

function unescape(s) {
  return s.replace(/\\(u\{[0-9a-fA-F]+\}|u[0-9a-fA-F]{4}|x[0-9a-fA-F]{2}|[0-7]{1,3}|[\s\S])/g, (m, e) => {
    if (e[0] === 'u') {
      const hex = e[1] === '{' ? e.slice(2, -1) : e.slice(1);
      return String.fromCodePoint(parseInt(hex, 16));
    }
    if (e[0] === 'x') return String.fromCharCode(parseInt(e.slice(1), 16));
    switch (e) {
      case 'n': return '\n';
      case 't': return '\t';
      case 'r': return '\r';
      case 'b': return '\b';
      case 'f': return '\f';
      case 'v': return '\v';
      case '0': return '\0';
      case '\n': return '';
      default: return e;
    }
  });
}

// A literal segment -> {text, args} (args are raw expression sources) or null.
function literal(seg) {
  const s = seg.trim();
  if (!s) return null;
  if (s[0] === '"' || s[0] === "'") {
    const q = s[0];
    let i = 1;
    while (i < s.length) {
      if (s[i] === '\\') { i += 2; continue; }
      if (s[i] === q) break;
      i++;
    }
    if (i !== s.length - 1) return null;
    return { text: unescape(s.slice(1, -1)), args: [] };
  }
  if (s[0] === '`') {
    let i = 1;
    let text = '';
    const args = [];
    while (i < s.length) {
      const c = s[i];
      if (c === '\\') { text += unescape(s.slice(i, i + 2)); i += 2; continue; }
      if (c === '`') {
        if (i !== s.length - 1) return null;
        return { text, args };
      }
      if (c === '$' && s[i + 1] === '{') {
        const stop = skipBraced(s, i + 2);
        args.push(s.slice(i + 2, stop - 1).trim());
        text += '\u0001' + (args.length - 1) + '\u0001';
        i = stop;
        continue;
      }
      text += c;
      i++;
    }
    return null;
  }
  return null;
}

const slot = (n) => '\u0001' + n + '\u0001';

// Final message text: slot markers become {n}; literal braces are doubled.
function finalise(text) {
  let out = '';
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === '\u0001') {
      const end = text.indexOf('\u0001', i + 1);
      out += '{' + text.slice(i + 1, end) + '}';
      i = end;
      continue;
    }
    if (c === '{' || c === '}') { out += c + c; continue; }
    out += c;
  }
  return out;
}

function mkText(ctx, raw) {
  const en = finalise(raw);
  if (!/\p{L}/u.test(en)) return -1;
  // a stylesheet, not a message: "{...:...;...}"
  if (/\{[^{}]*:[^{}]*[;}]/.test(en)) return -1;
  if (/^<style/i.test(en)) return -1;
  const rec = { en, html: /<[a-z!/]/i.test(en), frag: /^[\s.,;:!?·—–)»]|[\s.,;:·—–(«]$/.test(en) };
  ctx.texts.push(rec);
  return ctx.texts.length - 1;
}

// Returns {code, texts} where code carries __K<n>__ key slots, or null.
function build(expr, ctx) {
  const s = expr.trim();
  if (!s) return null;
  if (/^T\s*\(/.test(s)) return null;

  if (s[0] === '(' && s.endsWith(')') && findTop(s.slice(1, -1), [')']) < 0) {
    const inner = build(s.slice(1, -1), ctx);
    return inner && { code: '(' + inner.code + ')', texts: ctx.texts.length };
  }

  const q = findTop(s, ['?']);
  if (q > 0) {
    const rest = s.slice(q + 1);
    let depth = 0;
    let colon = -1;
    for (let i = 0; i < rest.length; i++) {
      const c = rest[i];
      if (c === '"' || c === "'") { i = skipString(rest, i) - 1; continue; }
      if (c === '`') { i = skipTemplate(rest, i) - 1; continue; }
      if (c === '(' || c === '[' || c === '{') { depth++; continue; }
      if (c === ')' || c === ']' || c === '}') { depth--; continue; }
      if (depth) continue;
      if (c === '?') depth++;
      else if (c === ':') { colon = i; break; }
    }
    if (colon > 0) {
      const cond = s.slice(0, q).trim();
      const consSrc = rest.slice(0, colon);
      const altSrc = rest.slice(colon + 1);
      const a = build(consSrc, ctx);
      const b = build(altSrc, ctx);
      if (!a && !b) return null;
      return { code: `${cond} ? ${a ? a.code : consSrc.trim()} : ${b ? b.code : altSrc.trim()}` };
    }
  }

  for (const op of ['||', '&&', '??']) {
    const idx = findTop(s, [op]);
    if (idx > 0) {
      const a = build(s.slice(0, idx), ctx);
      const b = build(s.slice(idx + op.length), ctx);
      if (!a && !b) return null;
      return { code: `${a ? a.code : s.slice(0, idx).trim()} ${op} ${b ? b.code : s.slice(idx + op.length).trim()}` };
    }
  }

  const parts = splitTop(s, '+');
  if (parts.length > 1) {
    let text = '';
    const args = [];
    let any = false;
    for (const p of parts) {
      const lit = literal(p);
      if (lit) {
        any = true;
        if (lit.args.length) {
          let t = lit.text;
          for (let i = 0; i < lit.args.length; i++) {
            args.push(lit.args[i]);
            t = t.split('\u0001' + i + '\u0001').join(slot(args.length - 1));
          }
          text += t;
        } else {
          text += lit.text;
        }
      } else {
        args.push(p.trim());
        text += slot(args.length - 1);
      }
    }
    if (!any) return null;
    const k = mkText(ctx, text);
    if (k < 0) return null;
    return { code: `T(__K${k}__${args.length ? ', [' + args.join(', ') + ']' : ''})` };
  }

  const lit = literal(s);
  if (!lit) return null;
  let text = lit.text;
  const args = [...lit.args];
  for (let i = 0; i < args.length; i++) text = text.split('\u0001' + i + '\u0001').join(slot(i));
  const k = mkText(ctx, text);
  if (k < 0) return null;
  return { code: `T(__K${k}__${args.length ? ', [' + args.join(', ') + ']' : ''})` };
}

export function extractJsSites(src, file, lineBase = 0) {
  const sites = [];
  for (const sink of SINKS) {
    sink.re.lastIndex = 0;
    let m;
    while ((m = sink.re.exec(src))) {
      const start = m.index + m[0].length;
      const end = exprEnd(src, start, sink.call);
      const ctx = { texts: [] };
      const built = build(src.slice(start, end), ctx);
      if (!built || !ctx.texts.length) continue;
      sites.push({
        file,
        kind: sink.kind,
        start,
        end,
        line: lineBase + src.slice(0, start).split('\n').length - 1,
        texts: ctx.texts,
        en: ctx.texts[0].en,
        html: ctx.texts.some((t) => t.html),
        frag: ctx.texts.some((t) => t.frag),
        replacement: (keyOf) => built.code.replace(/__K(\d+)__/g, (mm, i) => JSON.stringify(keyOf(ctx.texts[Number(i)].en))),
      });
    }
  }
  sites.sort((a, b) => a.start - b.start || a.end - b.end);
  return sites;
}

export { build as _build };
