# The language assets

One copy of the strings, at the path the loader reads: `<data dir>/lang`. The installer stages this
directory to `<data dir>\lang` and nothing rewrites it at runtime; a dev or test run points
`AFRAIM72_DATA_DIR` at this directory in the tree. The page asks for the same path (`lang/`), so the
loader, the page and the installer cannot disagree about where the strings are.

## What is here

| path | what it is |
| --- | --- |
| `languages.json` | the language registry: code, name, native name, direction, target, status, measured coverage. The language menu renders from this list. |
| `locales/<code>.json` | one file per language, `{ "key": "value" }`. `en.json` is the source. |
| `locales/<code>.source.json` | build metadata: `sha256` (first 16 hex) of the English each value was translated from, taken at `_seeded_at`. A mismatch means the English moved and the value was not retranslated. |
| `locales/<code>.same.json` | build metadata: `{ key: reason }` for values spelled exactly like the English because that is the correct word in that language. A value identical to English and not named here is a miss. |
| `locales/<code>.allow-words.json` | build metadata: words that are correctly the same as English, exempted from the embedded-English gate, each with its reason. |
| `catalog.build.json` | build artefact: every key with its English and the surfaces that use it. **Not** the loader's bundle-shaped `catalog.json`. The loader ignores this file by name. |

The sidecars and the build artefact are skipped by the loader because their file stem contains a dot
(`ar.source`, `catalog.build`), which is not a language code.

Build metadata that never ships stays in `RUST/web/i18n/`: `allow-english.json`, `dnt.json`,
`runs.json`, `source-fixes.json`, `translate/`.

## Counted strings and their forms

A counted string is a base key whose forms are named by CLDR plural category: `t.peers`,
`t.peers.one`, `t.peers.other`, and for Arabic `t.peers.zero`, `.two`, `.few` and `.many` as well.
The interface asks `App::tr_n(base, n)`, which tries `<lang>.<base>.<category>`, then
`<lang>.<base>.other`, then the flat `<lang>.<base>`, and repeats those three in English.

**`tr_n` substitutes `{0}` and nothing else.** A form that states its number in the word - Arabic's
`.one` and `.two` - carries no `{0}` and is returned exactly as written, so any other slot in it
survives the plural step untouched. `torrent.connections` depends on that: `{0}` is the count,
`{1}` is the size, and `اتصال واحد · {1}` comes back from `tr_n` with its size slot still in place
for the caller to fill. The rule that follows is the one to keep: **a form must never drop a slot
the flat base carries.** `tr_n` cannot notice a hole, and the sentence would ship with one.

A language with no form for a base is not a gap. Chinese has a single category; Hindi's nouns do not
inflect and nothing in a counted phrase agrees with the number; Czech's `připojení` is invariant
across one, few and other. Those carry the flat base alone. A language whose forms come out
identical - Turkish after a numeral, where `5 bağlantı` takes no plural - carries the forms written
out anyway, so the chain resolves in one step. `check.mjs` names the languages that have no forms
for a base at all, which is why that warning reads `zh (6/6) hi (4/6)` and is a statement about the
languages rather than a fault in the file.

## The gates

    cd RUST
    node tools/i18n/extract.mjs --check   # nothing user-visible is hard-coded in the page
    node tools/i18n/check.mjs             # coverage, placeholders, same-lists, allow-list, names
    node tools/i18n/embedded.mjs          # no English glued onto a translation
    node tools/i18n/source.mjs            # no value translated from English that has since moved
    CHROME=google-chrome node tools/i18n/load.mjs        # every listed language loads, applies, mirrors
    node tools/i18n/rendered.mjs          # every screen, in every offered language

`check.mjs --update` rewrites the measured coverage in `languages.json`. Every tool resolves this
directory from the repository root, so the gates run from any checkout.
