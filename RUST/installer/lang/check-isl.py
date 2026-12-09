"""Prove an .isl against the compiler's own Default.isl: same key set, no English left, placeholders kept."""
import os, re, sys, collections, glob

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

def find_default_isl():
    """The Default.isl that ships with the Inno installation iscc will use.

    Comparing against the compiler that actually builds the package means the check cannot
    drift from a pinned snapshot, and it needs no extra artefact in the repository. The
    installation directory is looked for the way iscc itself is found: an explicit
    INNO_SETUP_DIR first (the workflow sets it from the iscc it located), then the usual
    Program Files locations, then a bounded search of the drive."""
    candidates = []
    env = os.environ.get('INNO_SETUP_DIR')
    if env:
        candidates.append(os.path.join(env, 'Default.isl'))
    for base in (
        os.environ.get('ProgramFiles(x86)'),
        os.environ.get('ProgramFiles'),
        r'C:\Program Files (x86)',
        r'C:\Program Files',
    ):
        if base:
            for version in ('Inno Setup 6', 'Inno Setup 5'):
                candidates.append(os.path.join(base, version, 'Default.isl'))
    for candidate in candidates:
        if os.path.isfile(candidate):
            return candidate
    found = sorted(glob.glob(r'C:\**\Default.isl', recursive=True))
    return found[0] if found else None


DEFAULT_ISL = find_default_isl()
if not DEFAULT_ISL:
    sys.exit(
        'cannot locate Default.isl from the Inno Setup installation '
        '(looked in INNO_SETUP_DIR, Program Files\\Inno Setup 6, then the drive); '
        'the check proves the text against the compiler that builds, so it will not run without it'
    )
print('comparing against %s' % DEFAULT_ISL)
PINNED = parse(DEFAULT_ISL)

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
