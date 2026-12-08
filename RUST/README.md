# AFRAIM72 — Rust port (in progress)

This folder contains the Rust migration of AFRAIM72. Phase 2 (module by module) is in progress:
58 modules ported (one `pub mod` per module in `lib.rs`), **409 Rust tests** passing under `RUST/tools/gate.sh` (fmt + clippy + test). A thin `afraim72-cli` binary (`cargo run -p afraim72-cli -- --help`) exposes the C# CLI's exit codes and streams, and `afraim72-ui` hosts the approved Web kit in a tao/wry window.

Start with `PORTING_STATUS.md` (resume point, what is ported, what remains), then `DECISIONS.md`,
`DIFFERENCES.md` and `MAPPING.md` (per-class mapping). `MIGRATION_INVENTORY.md` and
`MIGRATION_PLAN.md` are the Phase 0 analysis. `bash RUST/tools/parity.sh` checks the recorded C#
golden fixture against the Rust differential tests.