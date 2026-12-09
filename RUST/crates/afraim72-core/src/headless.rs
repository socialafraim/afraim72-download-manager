//! Ported from HeadlessRunner.cs — C#-parity headless entry.
//!
//! Ported from `HeadlessRunner.RunAsync` (direct-link half). The polling loop is replaced by a
//! synchronous job — see `DIFFERENCES.md` item 34.

pub fn run(
    args: &[String],
    data_dir: &std::path::Path,
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    crate::cli::run(args, data_dir, out, err)
}
