"""Prove an .isl against the pinned Default.isl: same key set, no English left, placeholders kept."""
import json, re, sys, collections

PINNED = json.load(open('/downloads/inno-6.7.3-keys.json', encoding='utf-8'))
TARGET = sys.argv[1] if len(sys.argv) > 1 else None
LANG = sys.argv[2] if len(sys.argv) > 2 else None
if not TARGET:
    sys.exit('usage: check-isl.py <file.isl> <lang-code>')

def parse(path):
    sec, out = None, {}
    for line in open(path, encoding='utf-8-sig'):
        s = line.strip()
        if s.startswith('[') and s.endswith(']'):
            sec = s.strip('[]'); continue
        if not s or s.startswith(';'): continue
        m = re.match(r'^([A-Za-z][A-Za-z0-9]*)=(.*)$', s)
        if m and sec: out.setdefault(sec, {})[m.group(1)] = m.group(2)
    return out

got = parse(TARGET)
errors = []
for sec in ('Messages', 'LangOptions'):
    want = set(PINNED.get(sec, {}))
    have = set(got.get(sec, {}))
    for k in sorted(want - have): errors.append('missing %s.%s' % (sec, k))
    for k in sorted(have - want): errors.append('not in the pinned set: %s.%s' % (sec, k))
ph = lambda t: collections.Counter(re.findall(r'%[0-9]|%n', t))
for k, en in PINNED.get('Messages', {}).items():
    v = got.get('Messages', {}).get(k)
    if v is None: continue
    if not en.strip(): continue  # a message that is empty in the source has nothing to translate
    if not re.search(r'[A-Za-z\u0600-\u06FF]', en): continue  # pure placeholders/punctuation
    if v.strip() == en.strip(): errors.append('still English: Messages.%s' % k)
    if ph(v) != ph(en): errors.append('placeholder mismatch: Messages.%s %s vs %s' % (k, dict(ph(v)), dict(ph(en))))
print('%s: %d messages, %d errors' % (LANG or TARGET, len(got.get('Messages', {})), len(errors)))
for e in errors[:40]: print('  ' + e)
sys.exit(1 if errors else 0)
