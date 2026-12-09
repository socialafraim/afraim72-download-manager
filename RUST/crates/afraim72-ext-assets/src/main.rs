//! afraim72-ext-assets CLI — emits / verifies the embedded browser-extension
//! assets (chrome + firefox trees) byte-identically.
//!
//!   afraim72-ext-assets emit <dest-root>     write every file to <dest-root>/<rel_path>
//!   afraim72-ext-assets verify <dest-root>   byte-compare each file; exit 0 only when identical
//!   afraim72-ext-assets list                 print the embedded rel_paths + sizes
//!
//! `emit` output is what the byte-identity test pins against
//! installer/extension/2.6.0/ — treat this binary, not an editor, as the way
//! the shipped extension files are produced.

use afraim72_ext_assets::{emit_ext, ext_assets, verify_asset};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage(out: &mut impl Write) {
    let _ = writeln!(
        out,
        "afraim72-ext-assets — embedded AFRAIM72 Connector 2.6.0 extension assets (chrome+firefox)\n\
         USAGE:\n  \
         afraim72-ext-assets emit <dest-root>    write all embedded files under <dest-root>\n  \
         afraim72-ext-assets verify <dest-root>  byte-compare on-disk files vs embedded (exit 0 = identical)\n  \
         afraim72-ext-assets list                list the embedded rel_paths and byte sizes"
    );
}

fn cmd_emit(dest: &Path) -> ExitCode {
    match emit_ext(dest) {
        Ok(n) => {
            for a in ext_assets() {
                println!("wrote {}", a.rel_path);
            }
            println!("{n} file(s) emitted under {}", dest.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("emit failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_verify(dest: &Path) -> ExitCode {
    let mut ok = 0usize;
    let mut bad = 0usize;
    let mut missing = 0usize;
    for a in ext_assets() {
        let path: PathBuf = dest.join(a.rel_path);
        match verify_asset(dest, a.rel_path) {
            Ok(true) => {
                println!("OK       {}", a.rel_path);
                ok += 1;
            }
            Ok(false) => {
                println!("MISMATCH {} ({} bytes expected)", a.rel_path, a.bytes.len());
                bad += 1;
            }
            Err(e) => {
                println!(
                    "MISMATCH {} (missing or unreadable: {} — {})",
                    a.rel_path,
                    path.display(),
                    e
                );
                missing += 1;
            }
        }
    }
    println!("{ok} identical, {bad} mismatched, {missing} missing/unreadable");
    if bad == 0 && missing == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn cmd_list() -> ExitCode {
    for a in ext_assets() {
        println!("{:>9}  {}", a.bytes.len(), a.rel_path);
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("emit") => match args.get(2) {
            Some(dest) => cmd_emit(Path::new(dest)),
            None => {
                eprintln!("error: `emit` requires <dest-root>");
                usage(&mut std::io::stderr());
                ExitCode::from(2)
            }
        },
        Some("verify") => match args.get(2) {
            Some(dest) => cmd_verify(Path::new(dest)),
            None => {
                eprintln!("error: `verify` requires <dest-root>");
                usage(&mut std::io::stderr());
                ExitCode::from(2)
            }
        },
        Some("list") => cmd_list(),
        _ => {
            usage(&mut std::io::stderr());
            ExitCode::from(2)
        }
    }
}
