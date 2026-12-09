// Builds the structured runs a native interface paints, from the English catalog.
//   node runs.mjs            writes web/i18n/runs.json
// A catalog string can carry markup (<b class="num">, <span class="dim">, <small>, <br>). A native
// UI cannot paint HTML, so every key becomes an ordered list of runs: text plus the style names
// that apply to it, with positional placeholders kept as their own runs. Anything the runs cannot
// express is flagged rather than dropped.
import fs from 'node:fs';
import path from 'node:path';

const WEB = process.env.A72_WEB || '/downloads/work/RUST/web';
const I18N = path.join(WEB, 'i18n');
const cat = JSON.parse(fs.readFileSync(path.join(I18N, 'catalog.json'), 'utf8'));
const en = JSON.parse(fs.readFileSync(path.join(I18N, 'locales/en.json'), 'utf8'));

// Tag -> style name. A class adds its own name, so class="num" becomes the style "num".
const TAG_STYLE = { b: 'bold', strong: 'bold', i: 'italic', em: 'italic', small: 'small', code: 'mono', kbd: 'mono', br: 'break', a: 'link', u: 'underline' };
const CLASS_STYLE = { num: 'num', dim: 'dim', cn: 'cn', flag: 'flag', sc: 'sc', kb: 'kb', inf: 'inf', ok: 'ok', bad: 'bad', warn: 'warn', b: 'bold' };

function parse(html) {
  const runs = [];
  const flags = new Set();
  const ph = [];
  const stack = [];
  const push = (t, styles, placeholder) => {
    if (!t) return;
    const s = styles.slice().sort();
    const last = runs[runs.length - 1];
    if (last && placeholder === undefined && last.ph === undefined && last.s.join(',') === s.join(',')) last.t += t;
    else runs.push(placeholder === undefined ? { t, s } : { t, s, ph: placeholder });
  };
  const re = /<!--[\s\S]*?-->|<(\/?)([a-zA-Z][a-zA-Z0-9]*)((?:[^>"']|"[^"]*"|'[^']*')*)>/g;
  let at = 0, m;
  const text = (chunk) => {
    if (!chunk) return;
    let i = 0;
    for (const part of chunk.split(/(\{\d+\})/)) {
      if (!part) continue;
      const p = /^\{(\d+)\}$/.exec(part);
      const styles = stack.flatMap((s) => s);
      if (p) { ph.push(Number(p[1])); push(part, styles, Number(p[1])); }
      else push(part, styles);
      i += part.length;
    }
  };
  while ((m = re.exec(html))) {
    text(html.slice(at, m.index));
    at = re.lastIndex;
    if (m[0].startsWith('<!--')) continue;
    const closing = m[1] === '/';
    const tag = m[2].toLowerCase();
    const attrs = m[3] || '';
    if (closing) { stack.pop(); continue; }
    const style = [];
    if (TAG_STYLE[tag]) style.push(TAG_STYLE[tag]);
    else if (tag !== 'span') flags.add('tag:' + tag);
    const cls = /class\s*=\s*"([^"]*)"/.exec(attrs);
    if (cls) {
      flags.add('class-ref');
      for (const c of cls[1].split(/\s+/).filter(Boolean)) style.push(CLASS_STYLE[c] || c);
    }
    if (/style\s*=/.test(attrs)) flags.add('inline-style');
    if (/^(br|img|input|hr)$/.test(tag)) { if (TAG_STYLE[tag] === 'break') push('\n', stack.flatMap((s) => s)); continue; }
    stack.push(style);
  }
  text(html.slice(at));
  return { runs, flags: [...flags].sort(), ph };
}

const out = {};
const summary = { keys: 0, plain: 0, single_run: 0, multi_run: 0, with_placeholder: 0, with_class_ref: 0, with_inline_style: 0, with_unknown_tag: 0, empty: 0 };
for (const key of Object.keys(cat).sort()) {
  const html = en[key];
  if (typeof html !== 'string') continue;
  const { runs, flags, ph } = parse(html);
  const plain = runs.map((r) => r.t).join('');
  out[key] = {
    runs,
    plain,
    placeholders: ph,
    flags,
    shape: runs.length === 0 ? 'empty' : (runs.length === 1 && runs[0].s.length === 0 ? 'plain' : (runs.length === 1 ? 'styled' : 'runs'))
  };
  summary.keys++;
  if (out[key].shape === 'empty') summary.empty++;
  else if (out[key].shape === 'plain') summary.plain++;
  else if (out[key].shape === 'styled') summary.single_run++;
  else summary.multi_run++;
  if (ph.length) summary.with_placeholder++;
  if (flags.includes('class-ref')) summary.with_class_ref++;
  if (flags.includes('inline-style')) summary.with_inline_style++;
  if (flags.some((f) => f.startsWith('tag:'))) summary.with_unknown_tag++;
}

const dest = path.join(I18N, 'runs.json');
fs.writeFileSync(dest, JSON.stringify({ source: 'catalog.json', keys: summary.keys, summary, runs: out }, null, 1) + '\n');
console.log(JSON.stringify(summary, null, 1));
console.log('written', dest, fs.statSync(dest).size, 'bytes');
for (const k of ['t.complete-17', 't.installed-2', 't.msg-8b8795', 't.cancel']) {
  if (out[k]) console.log(k, JSON.stringify(out[k].runs).slice(0, 240));
}
