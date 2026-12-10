# Decisions that hold across the rebuild

Short records of choices that would otherwise be re-litigated page by page.

## The language-key pin is a guard, not a comment

`afraim72-core/src/i18n/assets.rs` pins the number of language keys the catalogue reports. It
moves only in the same commit as the catalogue change that moved it, with both numbers in the
commit message (old and new) and the reason. History so far: 1232 at f657d2d, 1233 after the
dnt rule that requires a digit before a short value counts as a measurement, 1234 after the
category delete confirm, 1236 after the queue row sentence and the video-tools sentence. A red
pin means the catalogue moved and the record did not.

## The gate is one script, never a hand-typed chain

`RUST/check.sh` runs clippy, the tests, `check.mjs` and `manifest.mjs --check`, in that order,
stopping at the first failure. It exists because `cargo test ... | tail` exits with the status
of `tail`: a failing test passed a commit through once. Never pipe a gate into anything; run the
script.

## A control the engine cannot back is shown, disabled, with one sentence

Never hidden, never a control that silently does nothing, and never an invented value in its
place. The sentence comes from the catalogue, not from this tree, and the key must already exist
before a page claims it. `RUST/KNOWN-DIFFERENCES.md` is the list; a row there that names a
sentence the catalogue does not carry is a defect in that file.

## Catalogue changes arrive as i18n patches

The i18n agent owns the fourteen packs. This tree applies its patches and never edits the packs
by hand. Each new native key needs four touch points: `NATIVE_UI_KEYS` in core,
`RUST/web/i18n/native-ui-keys.json` (same set, not just the same length), a `catalog.build.json`
entry with `sites: ["native-ui"]`, and removal from `pending-consumer.json` once the page paints
it. `manifest.mjs --write` is the tool's own remedy after the mirror changes.

## Another agent's bundle is formatted before it lands

Every bundle is fmt-dirty until proven otherwise: the gate is `cargo fmt --all -- --check` on the
head, and CI is the judge, not the box the bundle was cut on. When `cargo fmt --all` only moves
whitespace, commas and the braces around a closure body, the tree applies it as its own commit,
and that commit carries its own evidence: the token counts before and after, a comparison with
formatting removed, and the paren counts unchanged. A difference that survives the token
comparison is a real edit and stops the commit.

## i18n gate debt (recorded 2026-12-09)

- `RUST/tools/i18n/extract.mjs --check` scans the markup and the external JS files, but not the
  `<script>` blocks inside `index.html`. Strings built there do reach the screen: with one item in
  the queue, an Arabic render shows the row buttons from `rowAction` (index.html:3085-3089) as
  Pause / Resume / Start / Retry / Redownload / Open, and the active card (index.html:3100-3109) as
  "of 4.8 MB · ETA 00:03" / "resumable" / "2 parts", with `title="Pause"`. The gate still prints
  "no hard-coded user-visible strings", so its pass is not evidence for strings built in inline
  script until the scanner covers them.

## libtorrent for the counterpart tests (recorded 2026-12-09)

- `linux-ci.yml` pins Python 3.11 for the libtorrent counterpart with the comment that 2.1.3
  ships cp311 manylinux wheels and a runner without one would build from source. That comment
  is out of date: PyPI also publishes
  `libtorrent-2.1.3-cp310-cp310-manylinux_2_17_x86_64.manylinux2014_x86_64.whl`, and
  `python3 -m pip install --user "libtorrent==2.1.3.*"` on Python 3.10.12 installed it and
  imported 2.1.3.0, so the counterpart proof can run on a plain 3.10 box.
- The workflow was **not** changed. 3.11 works and a green gate is not this round's work. The
  note is here so the next person does not repeat the search, and does not "fix" the comment by
  loosening the pin without a run behind it.

## Managed ffmpeg is one pinned stable build, never a nightly (recorded 2026-12-10)

- `afraim72-core/src/tools_install.rs` pins ffmpeg **9.1**, the gyan.dev win64 *essentials*
  build: `https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip`,
  sha256 `b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd`. The version was
  read once from `https://www.gyan.dev/ffmpeg/builds/release-version`, which answered `9.1`
  on 2026-12-10, and the archive was downloaded once and hashed: 119,467,219 bytes, digest
  equal to the published sidecar. The runtime does not read the release channel.
- Why not "latest": BtbN/FFmpeg-Builds publishes only `master` (nightly) Windows assets in
  its rolling release (49 assets, `checksums.sha256` in sha256sum form, the win64-gpl zip at
  206,101,208 bytes). A nightly changes between two installs of the same version of this
  program, so a recorded digest stops identifying one file and a bug report stops being
  reproducible. A pinned stable build keeps the digest meaningful.
- The sidecar shape is its own format and its own parser: gyan.dev publishes **one bare
  sha256 line**, no filename and no trailing newline (the file is exactly 64 bytes).
  `bare_sidecar_digest` refuses anything that is not exactly one 64-hex token, and the
  published value must also equal the pinned digest, so an upstream swap behind a pinned
  version is refused rather than installed.
- The archive was read once before anything claimed what is in it: 49 entries under one root
  `ffmpeg-9.1-essentials_build/`, with `bin/ffmpeg.exe` 110,590,976 B, `bin/ffplay.exe`
  112,080,896 B and `bin/ffprobe.exe` 110,374,912 B. `ffplay.exe` is present and is **not**
  landed: a media player is not part of a download manager, and it is 112 MB on disk.
- The pinned build is a Windows build, so the install says so by name on any other platform
  (use the system package manager) instead of landing a PE file renamed to `ffmpeg`. The
  install and the update are the same function: a pin the managed binary already reports
  downloads nothing at all.
