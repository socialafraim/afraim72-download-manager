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
