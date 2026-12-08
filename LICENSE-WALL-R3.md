# LICENSE-WALL-R3.md

License wall for the AFRAIM72 Rust workspace, generated from `Cargo.lock` on 2026-12-08.

Purpose: prove that every shipped dependency is permissively licensed, and name anything that is not.

A package passes when at least one alternative in its SPDX expression is permissive (a dual licence lets us pick the permissive side).

## Verdict

**PASS - all 208 packages offer a permissive licence** (MIT / Apache-2.0 / BSD / ISC / Zlib / 0BSD / Unlicense / CC0 / Unicode-3.0, alone or as one alternative of a dual licence). No package in the graph is copyleft-only or missing a licence field.

## Families present

| Family | Packages |
|---|---|
| MIT OR Apache-2.0 | 147 |
| MIT | 30 |
| Unicode-3.0 | 18 |
| Apache-2.0 | 8 |
| BSD | 4 |
| other (Zlib) | 1 |

## How this was produced

`cargo metadata --format-version 1 --locked` in `RUST/`, then the `license` field of every resolved package.
Regenerate after any dependency change; a package with no licence field, or one whose only alternatives are copyleft, fails this wall.
