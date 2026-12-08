# LICENSE-WALL.md

License wall for the AFRAIM72 Rust workspace, generated from `RUST/Cargo.lock` by
`RUST/tools/licence_wall.py`. Regenerate after any dependency change.

Purpose: prove that every dependency is permissively licensed, and name anything that
is not. A package passes when at least one alternative in its SPDX expression is
permissive (a dual licence lets us take the permissive side). File-level copyleft
(MPL-2.0, EPL, CDDL) also passes, but is disclosed by name below. Strong copyleft
(GPL, AGPL, LGPL, OSL, CC-BY-SA) fails the wall.

## Verdict

**PASS - 397 packages checked** (379 unique names in `Cargo.lock`;
203 of them linked into the shipped Windows binaries).

* 0 strong-copyleft or unlicensed packages
* 5 weak-copyleft packages, disclosed: cssparser 0.38.0 (MPL-2.0), cssparser-macros 0.7.1 (MPL-2.0), dtoa-short 0.3.5 (MPL-2.0), option-ext 0.2.0 (MPL-2.0), selectors 0.41.0 (MPL-2.0)
* 2 dual-licensed packages where the permissive alternative is used

No package is strong-copyleft and none is missing a licence field.

## Families present

| Family | Packages |
|---|---|
| MIT OR Apache-2.0 | 181 |
| MIT | 91 |
| Apache-2.0 OR MIT | 22 |
| MIT/Apache-2.0 | 20 |
| Unicode-3.0 | 18 |
| Zlib OR Apache-2.0 OR MIT | 16 |
| Apache-2.0 | 8 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 5 |
| MPL-2.0 | 5 |
| Unlicense OR MIT | 4 |
| Apache-2.0/MIT | 3 |
| BSD-3-Clause | 3 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| Unlicense/MIT | 2 |
| Zlib | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 1 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| Apache-2.0 AND MIT | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Apache-2.0 WITH LLVM-exception | 1 |
| BSD-3-Clause AND BSD-2-Clause | 1 |
| ISC | 1 |
| MIT OR Apache-2.0 OR Zlib | 1 |
| MIT OR Zlib OR Apache-2.0 | 1 |

## How this was produced

`RUST/tools/licence_wall.py`: it reads every `[[package]]` entry in `RUST/Cargo.lock`,
fetches the `license` field for that exact version from the crates.io API (the sparse
index does not carry it), and marks the packages the Windows build links (`cargo
metadata --filter-platform x86_64-pc-windows-msvc`). A package with no licence field,
an unparsable expression, or only strong copyleft fails the wall and makes the script
exit 1.
