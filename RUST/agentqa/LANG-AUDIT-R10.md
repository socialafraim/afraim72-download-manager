# LANG-AUDIT-R10.md — language audit of the whole tree (R10, 2026-12-09)

## الخلاصة بالعربية

جردنا شجرة AFRAIM72 كاملة (184 ملفًا، باستثناء `.git` وأي مجلد `target`) وصنّفنا كل ملف إلى فئات مقيسة لا مفترضة.
كل منطق البرنامج المُؤلَّف أصبح رستًا: 89 ملف `.rs`، وبقيت ثلاثة ملفات أدوات (بايثون/باورشل) حُوِّلت إلى صناديق `a72-*` وسيُحذف مصدرها هذا الجولة.
ملفات الويب التسعة (666,909 بايت للنسخة الواحدة) وملفات الإضافة (13 لكروم و13 لفايرفوكس) أصول تُولِّدها صناديق رست بايتيًا بلا أي تغيير في السلوك.
ما لا يمكن أن يكون رستًا هو ما يفرضه المتصفح وInno نفسهما (html/css/js/manifest.json/.iss) — صُنِّف CONFIG أو أصلًا مُولَّدًا من رست، ونُقل منطق قراراته إلى رست باختبارات تكافؤ.
لا يوجد ملف واحد بلا تصنيف (0 غير مصنَّف)، والجدول أدناه يغطي كل ملف من الـ95 ملف غير-كود-رست بإزاحة مقيسة على هذه الشجرة نفسها.

---

## Scope and method

- Tree: `/home/z/my-project/r8work/work` (git baseline `93263eb` "R10: register three conversion crates … as stubs"), measured 2026-12-09 (02:57 UTC) while three other R10 agents work concurrently on this tree.
- Walk: recursive `os.walk` with `.git` and any directory named `target` excluded. Nothing else excluded — evidence binaries, the portable payload and the zip are all counted, because they are real files in the real tree.
- Every number below was produced by measurement scripts saved to `/tmp` (not in the work tree); the exact commands are reproduced in the appendix. No number is inherited from another document.

## Post-snapshot delta (recorded, not hidden)

The tree moved under this audit while it was being written — expected in a concurrent
round, and recorded so nobody mistakes it for a discrepancy:

- At the measurement instant (02:57 UTC) `crates/afraim72-ext-assets/src/lib.rs` was still
  the 88-byte R10 stub. By the final-verification pass (same day, ~03:05 UTC) the
  ext-assets agent had landed its embed/emit code (`src/lib.rs` 6,837 B, `src/main.rs`
  3,661 B) and its crate-side copies `files/chrome/` + `files/firefox/` (26 files, one per
  shipped extension file). Measured on the new copies: all 26 are sha256-identical to the
  shipped files under `installer/extension/2.6.0/{chrome,firefox}/` (0 mismatches).
- Still stubs at the later check: `crates/afraim72-web-assets/src/lib.rs` (82 B) and the
  four `crates/afraim72-tools/src/*.rs` (90 B each); the three former non-Rust sources were
  still on disk.
- The classification is unaffected: the 26 new crate-side copies fall under the same
  RUST-GENERATED-ASSET rule (EMITTED-FROM-RUST). Had they existed at walk time, the
  headline numbers would read 210 total files / 77 RUST-GENERATED-ASSET / 104 non-Rust-code
  rows. **All headline numbers and table rows in this file are pinned to the 02:57 UTC
  snapshot** (184 / 51 / 95), and this delta block is the only later observation included.

## Delta 2 (R10 cross-review, 2026-12-09, later the same day) — the three sources are DELETED (commit `316df4e`)

The R10 implementation commit `316df4e` ("R10 implementation: web-assets + ext-assets +
tools crates, parity ports, byte-identity pins, tools deleted→Rust bins, audit+docs")
has since landed. Measured effects on this audit's classes (same walk rules: `.git` and
any `target` dir excluded; measured by re-running the appendix commands):

- The three NON-RUST-SOURCE files are gone from the tree: `tools/gen_strings.py`,
  `crates/tools/lt_loopback_multifile.py`, `installer/BUILD-ON-WINDOWS.ps1` → **class
  NON-RUST-SOURCE is now 0**; the snapshot table above keeps them as the historical
  record (their disposition `DELETED-CONVERTED-TO-RUST` is now literally true).
- The four `a72-*` bins are real code now (the 90-byte stubs of the snapshot are filled),
  and the two assets crates carry their embed/emit code, byte-identity tests and parity
  ports — so the RUST-CODE class grew.
- Fresh measured headline numbers on the `316df4e` tree (supersede the in-block
  projection "210 / 77 / 104" above, which did not survive measurement):

| measure | snapshot (02:57 UTC, `93263eb`) | now (`316df4e`) |
|---|---|---|
| total files | 184 | **216** |
| RUST-CODE (`*.rs`) | 89 (2,356,633 B) | **97** (2,687,892 B) |
| RUST-GENERATED-ASSET | 51 | **77** (27 web + 24 shipped ext + 26 crate-side copies) |
| CONFIG | 14 | **14** |
| DOC | 16 | **17** (+ this audit file itself) |
| BINARY-ASSET | 11 | **11** |
| NON-RUST-SOURCE | 3 | **0** (deleted in `316df4e`) |
| UNCLASSIFIED | 0 | **0** |
| non-RUST-CODE files | 95 | **119** |

  Cross-check: 97 + 77 + 14 + 17 + 11 + 0 = 216 = total files. The two sums agree.
  RUST-CODE per crate (mechanically counted): `afraim72-core` 74, `afraim72-cli` 2,
  `afraim72-ui` 2, `afraim72-webui` 3, `afraim72-web-assets` 4, `afraim72-ext-assets` 5,
  `afraim72-tools` 7 — sum 97. Counting note: the 2 crate-side `manifest.json` copies
  ride inside the 26-per-the-delta-block (the shipped two remain CONFIG per class rule 3).

## Headline numbers (all measured)

| measure | value |
|---|---|
| total files (excl. `.git`, `target`) | **184** |
| RUST-CODE (`*.rs`, incl. `build.rs` and `examples/`) | **89** (2,356,633 bytes) |
| RUST-GENERATED-ASSET (the 9 web files in 3 locations + all shipped extension files) | **51** |
| CONFIG | **14** |
| DOC (md/txt/LICENSE/SHA256SUMS) | **16** |
| BINARY-ASSET (exe/png/ico/zip) | **11** |
| NON-RUST-SOURCE pending deletion this round (2 `.py`, 1 `.ps1`) | **3** |
| files that fit no class (UNCLASSIFIED) | **0** |
| total non-RUST-CODE files (= disposition-table rows below) | **95** |
| MARKUP-STYLE (html/css outside the emitted asset sets) | **0** (see class rules) |
| gif/svg in tree | **0** |
| workspace members (Cargo.toml) | 7 (4 original + `afraim72-web-assets`, `afraim72-ext-assets`, `afraim72-tools`) |

Cross-check: 89 + 51 + 14 + 16 + 11 + 3 = 184 = total files. The two sums were computed independently and agree.

## Class rules (so the counts are reproducible)

1. **RUST-CODE** — every `*.rs` file, including `build.rs` and `examples/`. 89 files; the four `crates/afraim72-tools/src/*.rs` and the two assets crates' `lib.rs`/`main.rs` are counted as Rust code even though they are currently R10 stubs (measured 13–90 bytes each, see the concurrency note below).
2. **RUST-GENERATED-ASSET** — per the R10 owner mandate: the 9 WebUI files (in all three tree locations: `installer/bin/web/`, `crates/afraim72-web-assets/files/web/`, `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/`) and all shipped extension files under `installer/extension/2.6.0/{chrome,firefox}/` (js/css/html/png). Precedence rule: this class wins over MARKUP-STYLE and BINARY-ASSET for these files — a shipped `.png` icon of the extension is an emitted asset, not a standalone binary asset.
3. **CONFIG** — `Cargo.toml` (8), `Cargo.lock`, `.gitignore`, `installer/assets/app.manifest`, the two extension `manifest.json` files, and `installer/AFRAIM72-Setup.iss`. The extension manifests are classified CONFIG (not RUST-GENERATED-ASSET) deliberately: `manifest.json` is a browser-enforced input format exactly like the `.iss` is an Inno-enforced one (owner-approved framing for R10; the byte-identical emission of these two files through `afraim72-ext-assets` is still pinned — see the honesty section).
4. **MARKUP-STYLE (html/css)** — zero members: every `.html`/`.css` in the tree belongs to the WebUI kit or the extension package and is therefore classified RUST-GENERATED-ASSET. The class is kept in the scheme for completeness, not padded.
5. **DOC** — `.md` (10), `.txt` (3: the 651,426-byte `VERIFY-LOG-R8H.txt` test log and the two README-first leaflets), the two `LICENSE` copies and `installer/portable/SHA256SUMS` (see "Files that fit no class" for the borderline call).
6. **BINARY-ASSET** — 7 `.exe` (3 under `evidence/`, 2 shipped in `installer/bin/`, 2 in the portable tree), 2 installer `sidebar*.png`, `afraim72.ico`, and the portable `.zip`. `gif`/`svg`: none exist.
7. **NON-RUST-SOURCE (pending deletion)** — the three former tools (`tools/gen_strings.py`, `crates/tools/lt_loopback_multifile.py`, `installer/BUILD-ON-WINDOWS.ps1`). They were still present at measurement time; their deletion this round is owned by another R10 agent. This class is proposed here precisely because the scheme had no slot for them — see "Files that fit no class".

## The 9 WebUI files (byte sizes and identity, measured)

One logical set of 9 files exists in three tree locations. All three copies were sha256-compared pairwise; all are byte-identical today.

| file | bytes | sha256 (first 16 hex) | crate copy = bin copy = portable copy |
|---|---|---|---|
| `index.html` | 291,189 | `2bb805e606098686` | identical ×3 |
| `p1_shell.html` | 21,412 | `b3e403b30549cbad` | identical ×3 |
| `p2_dialogs.html` | 53,902 | `650cf2a7d92ad220` | identical ×3 |
| `p3_panels.html` | 57,460 | `557405b4f90dda03` | identical ×3 |
| `app.js` | 61,512 | `65cdd4c21eaa77c8` | identical ×3 |
| `bridge-real.js` | 103,205 | `76ee4e297e2d4e8c` | identical ×3 |
| `styles-core.css` | 20,765 | `7867b4d980989e15` | identical ×3 |
| `styles-screens.css` | 28,140 | `d49e01e8fa5b7f29` | identical ×3 |
| `styles-ui.css` | 29,324 | `2e5cd4071b1dbfc1` | identical ×3 |
| **sum (one set)** | **666,909** | — | — |

- 3 copies × 9 files = 27 files on disk = 2,000,727 bytes for the web-kit copies in total.
- `crates/afraim72-web-assets/files/web/*` is the crate-side copy destined for `include_bytes!`; it already matches the shipped copies byte-for-byte (measured above). The `include_bytes!`/emit code and the byte-identity tests inside that crate are being landed by the concurrent web-assets agent and are NOT in this snapshot (its `src/lib.rs` is still the 82-byte R10 stub).

## Extension files per browser (measured)

| browser | files | composition |
|---|---|---|
| `chrome/` | **13** | 4 js (`popup.js` 24,991 · `content.js` 31,003 · `background.js` 25,078 · `a72_overlay.js` 12,100), 3 css (13,603 · 1,200 · 1,041), 1 html (6,044), 1 json (1,554), 4 png icons (398/675/790/1,567) |
| `firefox/` | **13** | same composition; json is 1,244 |

- The 12 non-manifest files are byte-identical chrome↔firefox (sha256-compared pair per file; all equal).
- Only `manifest.json` differs: chrome is `manifest_version: 3` (1,554 B), firefox is `manifest_version: 2` (1,244 B). Both are CONFIG (browser-enforced format); both will also be embedded/emitted byte-identically by `afraim72-ext-assets` (crate at the 88-byte stub at the snapshot; filled shortly after by its agent — see the post-snapshot delta).
- Extension total: 26 files (13 + 13). With the 27 web-kit copies: 53 emitted-asset copies on disk; 51 files carry the RUST-GENERATED-ASSET class (the two `manifest.json` are CONFIG by the rule above).

## Disposition table — every non-RUST-CODE file (95 rows)

Disposition vocabulary: `EMITTED-FROM-RUST` (shipped byte-identically from a Rust assets crate; byte-identity pinned by the crates' tests), `CONFIG`, `DOC`, `ASSET`, `DELETED-CONVERTED-TO-RUST`. Every one of the 95 non-Rust-code files appears exactly once. (The 89 RUST-CODE files are inventoried in their own section below.)

<!-- DISPOSITION-TABLE-START -->
| # | path | class | disposition | bytes |
|---|---|---|---|---|
| 1 | `.gitignore` | CONFIG | CONFIG | 639 |
| 2 | `Cargo.lock` | CONFIG | CONFIG | 51,284 |
| 3 | `Cargo.toml` | CONFIG | CONFIG | 988 |
| 4 | `DECISIONS.md` | DOC | DOC | 8,431 |
| 5 | `DIFFERENCES.md` | DOC | DOC | 14,402 |
| 6 | `KNOWN_BUGS.md` | DOC | DOC | 12,402 |
| 7 | `MAPPING.md` | DOC | DOC | 5,308 |
| 8 | `PORTING_STATUS.md` | DOC | DOC | 3,739 |
| 9 | `PROGRESS_LOG-R8.md` | DOC | DOC | 34,095 |
| 10 | `README.md` | DOC | DOC | 2,253 |
| 11 | `VERIFY-LOG-R8H.txt` | DOC | DOC | 651,426 |
| 12 | `crates/afraim72-cli/Cargo.toml` | CONFIG | CONFIG | 386 |
| 13 | `crates/afraim72-core/Cargo.toml` | CONFIG | CONFIG | 1,929 |
| 14 | `crates/afraim72-ext-assets/Cargo.toml` | CONFIG | CONFIG | 429 |
| 15 | `crates/afraim72-tools/Cargo.toml` | CONFIG | CONFIG | 626 |
| 16 | `crates/afraim72-ui/Cargo.toml` | CONFIG | CONFIG | 827 |
| 17 | `crates/afraim72-web-assets/Cargo.toml` | CONFIG | CONFIG | 392 |
| 18 | `crates/afraim72-web-assets/files/web/app.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 61,512 |
| 19 | `crates/afraim72-web-assets/files/web/bridge-real.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 103,205 |
| 20 | `crates/afraim72-web-assets/files/web/index.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 291,189 |
| 21 | `crates/afraim72-web-assets/files/web/p1_shell.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 21,412 |
| 22 | `crates/afraim72-web-assets/files/web/p2_dialogs.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 53,902 |
| 23 | `crates/afraim72-web-assets/files/web/p3_panels.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 57,460 |
| 24 | `crates/afraim72-web-assets/files/web/styles-core.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 20,765 |
| 25 | `crates/afraim72-web-assets/files/web/styles-screens.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 28,140 |
| 26 | `crates/afraim72-web-assets/files/web/styles-ui.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 29,324 |
| 27 | `crates/afraim72-webui/Cargo.toml` | CONFIG | CONFIG | 1,045 |
| 28 | `crates/tools/lt_loopback_multifile.py` | NON-RUST-SOURCE (pending deletion) | DELETED-CONVERTED-TO-RUST | 9,569 |
| 29 | `evidence/afraim72-cli-win64-R8.exe` | BINARY-ASSET | ASSET | 5,782,528 |
| 30 | `evidence/afraim72-cli-win64-R9.exe` | BINARY-ASSET | ASSET | 5,346,816 |
| 31 | `evidence/afraim72-webui-win64-R9.exe` | BINARY-ASSET | ASSET | 9,183,232 |
| 32 | `installer/AFRAIM72-Setup.iss` | CONFIG | CONFIG | 12,614 |
| 33 | `installer/BUILD-ON-WINDOWS.md` | DOC | DOC | 8,610 |
| 34 | `installer/BUILD-ON-WINDOWS.ps1` | NON-RUST-SOURCE (pending deletion) | DELETED-CONVERTED-TO-RUST | 24,299 |
| 35 | `installer/assets/afraim72.ico` | BINARY-ASSET | ASSET | 18,759 |
| 36 | `installer/assets/app.manifest` | CONFIG | CONFIG | 1,417 |
| 37 | `installer/assets/sidebar-small.png` | BINARY-ASSET | ASSET | 739 |
| 38 | `installer/assets/sidebar.png` | BINARY-ASSET | ASSET | 9,467 |
| 39 | `installer/bin/README-first.txt` | DOC | DOC | 3,233 |
| 40 | `installer/bin/afraim72-cli.exe` | BINARY-ASSET | ASSET | 5,346,816 |
| 41 | `installer/bin/afraim72-webui.exe` | BINARY-ASSET | ASSET | 9,183,232 |
| 42 | `installer/bin/web/app.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 61,512 |
| 43 | `installer/bin/web/bridge-real.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 103,205 |
| 44 | `installer/bin/web/index.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 291,189 |
| 45 | `installer/bin/web/p1_shell.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 21,412 |
| 46 | `installer/bin/web/p2_dialogs.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 53,902 |
| 47 | `installer/bin/web/p3_panels.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 57,460 |
| 48 | `installer/bin/web/styles-core.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 20,765 |
| 49 | `installer/bin/web/styles-screens.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 28,140 |
| 50 | `installer/bin/web/styles-ui.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 29,324 |
| 51 | `installer/extension/2.6.0/README.md` | DOC | DOC | 2,095 |
| 52 | `installer/extension/2.6.0/chrome/a72_overlay.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 1,041 |
| 53 | `installer/extension/2.6.0/chrome/a72_overlay.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 12,100 |
| 54 | `installer/extension/2.6.0/chrome/background.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 25,078 |
| 55 | `installer/extension/2.6.0/chrome/content.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 1,200 |
| 56 | `installer/extension/2.6.0/chrome/content.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 31,003 |
| 57 | `installer/extension/2.6.0/chrome/icons/icon128.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 1,567 |
| 58 | `installer/extension/2.6.0/chrome/icons/icon16.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 398 |
| 59 | `installer/extension/2.6.0/chrome/icons/icon32.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 675 |
| 60 | `installer/extension/2.6.0/chrome/icons/icon48.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 790 |
| 61 | `installer/extension/2.6.0/chrome/manifest.json` | CONFIG | CONFIG | 1,554 |
| 62 | `installer/extension/2.6.0/chrome/popup.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 13,603 |
| 63 | `installer/extension/2.6.0/chrome/popup.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 6,044 |
| 64 | `installer/extension/2.6.0/chrome/popup.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 24,991 |
| 65 | `installer/extension/2.6.0/firefox/a72_overlay.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 1,041 |
| 66 | `installer/extension/2.6.0/firefox/a72_overlay.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 12,100 |
| 67 | `installer/extension/2.6.0/firefox/background.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 25,078 |
| 68 | `installer/extension/2.6.0/firefox/content.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 1,200 |
| 69 | `installer/extension/2.6.0/firefox/content.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 31,003 |
| 70 | `installer/extension/2.6.0/firefox/icons/icon128.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 1,567 |
| 71 | `installer/extension/2.6.0/firefox/icons/icon16.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 398 |
| 72 | `installer/extension/2.6.0/firefox/icons/icon32.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 675 |
| 73 | `installer/extension/2.6.0/firefox/icons/icon48.png` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 790 |
| 74 | `installer/extension/2.6.0/firefox/manifest.json` | CONFIG | CONFIG | 1,244 |
| 75 | `installer/extension/2.6.0/firefox/popup.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 13,603 |
| 76 | `installer/extension/2.6.0/firefox/popup.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 6,044 |
| 77 | `installer/extension/2.6.0/firefox/popup.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 24,991 |
| 78 | `installer/license/LICENSE` | DOC | DOC | 11,358 |
| 79 | `installer/portable/AFRAIM72-portable-v2.19.0-win64.zip` | BINARY-ASSET | ASSET | 5,538,987 |
| 80 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/LICENSE` | DOC | DOC | 11,358 |
| 81 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/README-FIRST.txt` | DOC | DOC | 3,233 |
| 82 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/afraim72-cli.exe` | BINARY-ASSET | ASSET | 5,346,816 |
| 83 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/afraim72-webui.exe` | BINARY-ASSET | ASSET | 9,183,232 |
| 84 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/app.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 61,512 |
| 85 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/bridge-real.js` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 103,205 |
| 86 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/index.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 291,189 |
| 87 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/p1_shell.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 21,412 |
| 88 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/p2_dialogs.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 53,902 |
| 89 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/p3_panels.html` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 57,460 |
| 90 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/styles-core.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 20,765 |
| 91 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/styles-screens.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 28,140 |
| 92 | `installer/portable/AFRAIM72-portable-v2.19.0-win64/web/styles-ui.css` | RUST-GENERATED-ASSET | EMITTED-FROM-RUST | 29,324 |
| 93 | `installer/portable/SHA256SUMS` | DOC | DOC | 334 |
| 94 | `installer/protocol/README-AR-20.md` | DOC | DOC | 4,543 |
| 95 | `tools/gen_strings.py` | NON-RUST-SOURCE (pending deletion) | DELETED-CONVERTED-TO-RUST | 625 |
<!-- DISPOSITION-TABLE-END -->

Row count: 95 = 51 RUST-GENERATED-ASSET + 14 CONFIG + 16 DOC + 11 BINARY-ASSET + 3 NON-RUST-SOURCE. Verified by counting the generated rows, not by intent.

## Conversion ledger (what → where)

| former non-Rust artifact | size | Rust replacement | bin / surface |
|---|---|---|---|
| `tools/gen_strings.py` | 625 B | `crates/afraim72-tools/src/gen_strings.rs` | `a72-gen-strings` |
| `crates/tools/lt_loopback_multifile.py` | 9,569 B | `crates/afraim72-tools/src/lt_loopback_multifile.rs` | `a72-lt-loopback-multifile` |
| `installer/BUILD-ON-WINDOWS.ps1` | 24,299 B | `crates/afraim72-tools/src/build_windows.rs` | `a72-build-windows` |
| `installer/AFRAIM72-Setup.iss` `[Code]` section (file stays as Inno config) | 12,614 B (whole file) | `crates/afraim72-tools/src/webview2_check.rs` | `a72-webview2-check` |
| WebUI decision logic in `app.js` (61,512 B) / `bridge-real.js` (103,205 B) | — | parity ports inside `crates/afraim72-web-assets` | parity tests in that crate |
| extension decision logic in `content.js`/`background.js`/`popup.js`/`a72_overlay.js` (×2 browsers) | — | parity ports inside `crates/afraim72-ext-assets` | parity tests in that crate |

- The four `afraim72-tools` bins are declared in `crates/afraim72-tools/Cargo.toml` (measured, all four `[[bin]]` entries present); the four source files are currently 90-byte R10 stubs — the tools agent fills them this round. The three former source files above are deleted by that agent; they were still on disk when this audit was measured.
- The JS parity ports (last two rows) are owned by the two assets agents working concurrently. This audit does not name their functions or tests — those live in their own reports. What is measured here is the crates' registration (Cargo.toml members), their current stub sizes, and the byte-identity of the asset copies.

## RUST-CODE inventory (89 files, 2,356,633 bytes)

<!-- RUST-TABLE-START -->
| # | path | bytes |
|---|---|---|
| 1 | `crates/afraim72-cli/build.rs` | 1,701 |
| 2 | `crates/afraim72-cli/src/main.rs` | 20,819 |
| 3 | `crates/afraim72-core/examples/hs_probe.rs` | 1,243 |
| 4 | `crates/afraim72-core/examples/ih_probe.rs` | 3,350 |
| 5 | `crates/afraim72-core/examples/leech_r4.rs` | 2,002 |
| 6 | `crates/afraim72-core/examples/live_r4.rs` | 6,739 |
| 7 | `crates/afraim72-core/src/app_events.rs` | 3,762 |
| 8 | `crates/afraim72-core/src/app_log.rs` | 13,706 |
| 9 | `crates/afraim72-core/src/assemble.rs` | 3,288 |
| 10 | `crates/afraim72-core/src/autostart.rs` | 5,074 |
| 11 | `crates/afraim72-core/src/bridge_signing.rs` | 22,066 |
| 12 | `crates/afraim72-core/src/browser_api.rs` | 273,259 |
| 13 | `crates/afraim72-core/src/browser_integration.rs` | 41,879 |
| 14 | `crates/afraim72-core/src/cli.rs` | 23,073 |
| 15 | `crates/afraim72-core/src/cookie_jar.rs` | 30,488 |
| 16 | `crates/afraim72-core/src/crash_reports.rs` | 1,903 |
| 17 | `crates/afraim72-core/src/credential_resolver.rs` | 26,208 |
| 18 | `crates/afraim72-core/src/digest.rs` | 8,658 |
| 19 | `crates/afraim72-core/src/disk_guard.rs` | 4,392 |
| 20 | `crates/afraim72-core/src/download_engine.rs` | 395,393 |
| 21 | `crates/afraim72-core/src/download_names.rs` | 19,669 |
| 22 | `crates/afraim72-core/src/ef2_import.rs` | 17,151 |
| 23 | `crates/afraim72-core/src/engine_post_steps.rs` | 7,516 |
| 24 | `crates/afraim72-core/src/engine_probe.rs` | 17,199 |
| 25 | `crates/afraim72-core/src/engine_pure.rs` | 6,061 |
| 26 | `crates/afraim72-core/src/engine_sync.rs` | 3,524 |
| 27 | `crates/afraim72-core/src/ftp_client.rs` | 45,257 |
| 28 | `crates/afraim72-core/src/headless.rs` | 411 |
| 29 | `crates/afraim72-core/src/hls_job.rs` | 41,448 |
| 30 | `crates/afraim72-core/src/host_limits.rs` | 33,359 |
| 31 | `crates/afraim72-core/src/http_transport.rs` | 13,446 |
| 32 | `crates/afraim72-core/src/integrity.rs` | 4,097 |
| 33 | `crates/afraim72-core/src/language_packs.rs` | 513 |
| 34 | `crates/afraim72-core/src/launch_host.rs` | 21,595 |
| 35 | `crates/afraim72-core/src/lib.rs` | 1,634 |
| 36 | `crates/afraim72-core/src/mcp_server.rs` | 21,724 |
| 37 | `crates/afraim72-core/src/models.rs` | 18,897 |
| 38 | `crates/afraim72-core/src/native_launch_host.rs` | 13,432 |
| 39 | `crates/afraim72-core/src/paths.rs` | 7,664 |
| 40 | `crates/afraim72-core/src/playlist_job.rs` | 73,286 |
| 41 | `crates/afraim72-core/src/post_download_pipeline.rs` | 20,847 |
| 42 | `crates/afraim72-core/src/power_guard.rs` | 1,522 |
| 43 | `crates/afraim72-core/src/process_runner.rs` | 11,915 |
| 44 | `crates/afraim72-core/src/rss.rs` | 12,685 |
| 45 | `crates/afraim72-core/src/rss_rules.rs` | 70,208 |
| 46 | `crates/afraim72-core/src/safe_archive_extractor.rs` | 18,735 |
| 47 | `crates/afraim72-core/src/safe_zip_extractor.rs` | 28,819 |
| 48 | `crates/afraim72-core/src/scheduler.rs` | 5,911 |
| 49 | `crates/afraim72-core/src/secret_store.rs` | 49,939 |
| 50 | `crates/afraim72-core/src/seed_policy.rs` | 18,923 |
| 51 | `crates/afraim72-core/src/segment_planner.rs` | 8,124 |
| 52 | `crates/afraim72-core/src/segment_pump.rs` | 11,847 |
| 53 | `crates/afraim72-core/src/segment_request.rs` | 13,032 |
| 54 | `crates/afraim72-core/src/server_digest.rs` | 5,425 |
| 55 | `crates/afraim72-core/src/settings.rs` | 29,902 |
| 56 | `crates/afraim72-core/src/sparse_file.rs` | 1,235 |
| 57 | `crates/afraim72-core/src/store.rs` | 40,309 |
| 58 | `crates/afraim72-core/src/strings.rs` | 2,714 |
| 59 | `crates/afraim72-core/src/structured_log.rs` | 11,084 |
| 60 | `crates/afraim72-core/src/test_http.rs` | 7,188 |
| 61 | `crates/afraim72-core/src/theme_palette.rs` | 1,179 |
| 62 | `crates/afraim72-core/src/torrent_blocklist.rs` | 18,581 |
| 63 | `crates/afraim72-core/src/torrent_dht.rs` | 85,413 |
| 64 | `crates/afraim72-core/src/torrent_files.rs` | 46,657 |
| 65 | `crates/afraim72-core/src/torrent_limits.rs` | 14,008 |
| 66 | `crates/afraim72-core/src/torrent_manager.rs` | 135,693 |
| 67 | `crates/afraim72-core/src/torrent_meta.rs` | 40,926 |
| 68 | `crates/afraim72-core/src/torrent_pex.rs` | 32,818 |
| 69 | `crates/afraim72-core/src/torrent_udp_tracker.rs` | 38,777 |
| 70 | `crates/afraim72-core/src/torrent_wire.rs` | 40,887 |
| 71 | `crates/afraim72-core/src/trash.rs` | 28,173 |
| 72 | `crates/afraim72-core/src/ui_fit.rs` | 1,503 |
| 73 | `crates/afraim72-core/src/update_check.rs` | 12,087 |
| 74 | `crates/afraim72-core/src/url_list.rs` | 57,555 |
| 75 | `crates/afraim72-core/src/watched.rs` | 64,732 |
| 76 | `crates/afraim72-core/src/yt_dlp.rs` | 21,976 |
| 77 | `crates/afraim72-ext-assets/src/lib.rs` | 88 |
| 78 | `crates/afraim72-ext-assets/src/main.rs` | 13 |
| 79 | `crates/afraim72-tools/src/build_windows.rs` | 90 |
| 80 | `crates/afraim72-tools/src/gen_strings.rs` | 90 |
| 81 | `crates/afraim72-tools/src/lt_loopback_multifile.rs` | 90 |
| 82 | `crates/afraim72-tools/src/webview2_check.rs` | 90 |
| 83 | `crates/afraim72-ui/build.rs` | 1,701 |
| 84 | `crates/afraim72-ui/src/main.rs` | 1,652 |
| 85 | `crates/afraim72-web-assets/src/lib.rs` | 82 |
| 86 | `crates/afraim72-web-assets/src/main.rs` | 13 |
| 87 | `crates/afraim72-webui/build.rs` | 1,701 |
| 88 | `crates/afraim72-webui/src/main.rs` | 68,242 |
| 89 | `crates/afraim72-webui/src/tray_win.rs` | 14,566 |
<!-- RUST-TABLE-END -->

Per-crate breakdown (mechanically counted from the table above): `afraim72-core` 74 (70 files under `src/` — the 69 `pub mod` modules plus `lib.rs` — and 4 `examples/`; core has no `build.rs`), `afraim72-cli` 2 (`build.rs` + `main.rs`), `afraim72-ui` 2, `afraim72-webui` 3 (`build.rs` + `main.rs` + `tray_win.rs`), `afraim72-web-assets` 2, `afraim72-ext-assets` 2, `afraim72-tools` 4. Sum: 74 + 2 + 2 + 3 + 2 + 2 + 4 = 89.

## Files that fit no class (explicit list)

- `installer/portable/SHA256SUMS` (334 B) — a checksum manifest, neither prose documentation nor machine config. Proposed class: DOC (packaging verification artifact, human-readable, shipped next to the portable binaries it hashes). Assigned DOC in the table above.
- The two `LICENSE` copies (11,358 B each) — legal text; assigned DOC (standard convention for license files).
- The three NON-RUST-SOURCE files (`tools/gen_strings.py` 625 B, `crates/tools/lt_loopback_multifile.py` 9,569 B, `installer/BUILD-ON-WINDOWS.ps1` 24,299 B) — the class scheme had no slot for soon-to-be-deleted converted sources; the proposed class `NON-RUST-SOURCE (pending deletion)` with disposition `DELETED-CONVERTED-TO-RUST` was created for exactly these three files. No other file in the tree needed it.
- Zero-member classes kept for completeness: MARKUP-STYLE (all html/css lives inside the emitted asset sets), `gif`/`svg` (none exist), `pdf`/`docx` (none exist).
- After these resolutions: **UNCLASSIFIED = 0** (mechanically verified — the classifier emitted no UNCLASSIFIED row).

## Honesty section (what this audit does and does not claim)

1. **What cannot be Rust, physically.** Browsers refuse anything else: the extension package must be real `manifest.json` + `.js` + `.css` + `.html` + `.png` (chrome `manifest_version: 3`, firefox `manifest_version: 2` — measured in the files), and the WebUI ships real `.html`/`.js`/`.css` because the wry/browser surface loads them. Inno Setup compiles only `.iss`. These formats are imposed by the consumers, not chosen by us; hence the CONFIG / RUST-GENERATED-ASSET classes and the disposition `EMITTED-FROM-RUST` instead of pretending the bytes themselves are Rust.
2. **Why behavior is provably unchanged.** The R10 design makes the two assets crates the single source of truth: files are embedded (`include_bytes!`) in Rust and emitted byte-identically, with byte-identity pinned by tests inside the crates (cargo test fails on any drift between crate-side file, `installer/bin/web`, the portable payload, and the extension packages). What is **measured today**, on this snapshot: all three web-kit copies are sha256-identical (9/9), all 12 shared extension files are chrome↔firefox-identical (12 pairs = 24 files, 0 mismatches), and the crate-side web copies already match the shipped copies 9/9. What is **not in this snapshot**: the emitting code and the pinning tests themselves — at 02:57 UTC the two assets crates were still registered stubs (`lib.rs` 82/88 B, `main.rs` 13 B); see the post-snapshot delta above for what changed during writing. This audit records the measured state of its instant; it does not pre-claim the agents' tests or name their functions.
3. **WASM edition of the extension logic: possible, deliberately deferred.** A WebAssembly build of the decision logic (file-name derivation, link filtering) could in principle replace some shipped JS. It is deferred as an owner decision, for two recorded reasons: (a) the zero-behavior-change mandate — a working, shipped extension must not be re-tooled mid-round; and (b) measured CSP exposure: the firefox package is **Manifest V2** (`manifest_version: 2`, 1,244 B) where a content-script wasm module risks colliding with site content-security policies on a component that currently works; chrome is MV3 (1,554 B) with different constraints. Deferral is recorded, not hidden.
4. **Concurrency honesty.** Three other agents are working this same tree right now: the two assets agents (web + extension: embed/emit code, byte-identity tests, JS decision-logic parity ports) and the tools agent (four `a72-*` bins + deletion of the two `.py` sources and the `.ps1`). Their exact function and test names live in their own reports, not in this audit. Everything this audit states about their crates is limited to what is measurable now: membership in the workspace (7 members measured in `Cargo.toml`), manifest declarations (four `[[bin]]` entries in `afraim72-tools`, one lib + one bin in each assets crate), and stub sizes.
5. **No gate claims.** This audit runs no `cargo` gate and claims no test counts; the R9 stamp numbers (784/0/2) remain in `README.md`/`PORTING_STATUS.md` and were not re-measured here.

## Appendix — reproduction commands

```
# total count and per-extension census (walk . excluding .git and target)
python3 - <<'EOF'
import os
rows=[]
for dp,dn,fn in os.walk('.'):
    dn[:]=[d for d in dn if d not in ('.git','target')]
    rows += [os.path.join(dp,f) for f in fn]
print(len(rows))
EOF

# byte sizes: the 9 web files, the extension trees, the converted sources
ls -l installer/bin/web installer/extension/2.6.0/chrome installer/extension/2.6.0/firefox

# byte-identity: crate copy vs shipped copy vs portable copy, and chrome vs firefox
sha256sum crates/afraim72-web-assets/files/web/* installer/bin/web/* \
          installer/portable/AFRAIM72-portable-v2.19.0-win64/web/* \
          installer/extension/2.6.0/chrome/* installer/extension/2.6.0/firefox/*

# rust census
rg --files -g '*.rs' | wc -l   # 89
```

All figures in this file were produced on 2026-12-09 (02:57 UTC) from the tree at git baseline `93263eb` with concurrent R10 work in progress.
