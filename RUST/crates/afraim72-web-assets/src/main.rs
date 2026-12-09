//! `afraim72-web-assets` CLI.
//!
//! Subcommands:
//! * `emit <dest-root>`   — write the embedded web tree under `<dest-root>`.
//! * `verify <dest-root>` — byte-compare `<dest-root>` against the embedded
//!   tree, printing one OK/MISMATCH line per file; exit code 0 only when all
//!   9 files are identical.

use std::path::PathBuf;
use std::process::ExitCode;

use afraim72_web_assets::{emit_web, verify_web, web_assets};

const USAGE: &str =
    "usage: afraim72-web-assets emit <dest-root>\n       afraim72-web-assets verify <dest-root>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, dest] if cmd == "emit" => emit(&PathBuf::from(dest)),
        [cmd, dest] if cmd == "verify" => verify(&PathBuf::from(dest)),
        _ => {
            eprintln!("{}", USAGE);
            ExitCode::from(2)
        }
    }
}

fn emit(dest: &std::path::Path) -> ExitCode {
    match emit_web(dest) {
        Ok(()) => {
            println!(
                "afraim72-web-assets: emitted {} files under {}",
                web_assets().len(),
                dest.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("afraim72-web-assets: emit failed: {}", e);
            ExitCode::FAILURE
        }
    }
}

fn verify(dest: &std::path::Path) -> ExitCode {
    let rows = verify_web(dest);
    let mut ok_count = 0usize;
    for row in &rows {
        if row.identical {
            println!("OK {}", row.rel_path);
            ok_count += 1;
        } else if row.missing {
            println!("MISMATCH {} (missing)", row.rel_path);
        } else {
            println!("MISMATCH {}", row.rel_path);
        }
    }
    if ok_count == rows.len() {
        println!("verify: {}/{} identical", ok_count, rows.len());
        ExitCode::SUCCESS
    } else {
        eprintln!("verify: FAILED — {}/{} identical", ok_count, rows.len());
        ExitCode::FAILURE
    }
}
