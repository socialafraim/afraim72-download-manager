//! `a72-build-windows` — thin CLI over the `BUILD-ON-WINDOWS.ps1` port
//! ([`afraim72_tools::build_steps`]). The step bodies, the report file and the
//! fail-fast behavior all live in the library (tested there); this binary only parses
//! the CLI shape the runbook needs:
//!
//! ```text
//! a72-build-windows                    # run every step in order, fail-fast
//! a72-build-windows --list             # print the ordered step list and exit 0
//! a72-build-windows --only <step>      # run exactly one step (by CLI name)
//! a72-build-windows --from <n|step>    # resume from a step number or name
//! a72-build-windows --report <path>    # WINDOWS-RUN-REPORT.txt location override
//! ```
//! Exit code 0 = all selected steps passed, 1 = a step failed (the report names it).

fn print_usage() {
    println!(
        "usage: a72-build-windows [--list] [--only <step>] [--from <n|step>] [--report <path>]"
    );
    println!("steps (in runbook order):");
    for s in afraim72_tools::build_steps::STEPS.iter() {
        println!("  {:>2}. {:<20} {}", s.num, s.name, s.title);
    }
    println!(
        "the run lands in WINDOWS-RUN-REPORT.txt (same [HH:mm:ss] [LEVEL] line format as the ps1)."
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut only: Option<String> = None;
    let mut from: Option<String> = None;
    let mut report: Option<std::path::PathBuf> = None;
    let mut list = false;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].clone();
        let take_value = |i: &mut usize, flag: &str| -> Option<String> {
            *i += 1;
            let v = args.get(*i).cloned();
            if v.is_none() {
                eprintln!("a72-build-windows: {flag} needs a value (--help shows usage)");
                std::process::exit(1);
            }
            v
        };
        match arg.as_str() {
            "--list" => list = true,
            "--only" => only = take_value(&mut i, "--only"),
            "--from" => from = take_value(&mut i, "--from"),
            "--report" => {
                report = take_value(&mut i, "--report").map(std::path::PathBuf::from);
            }
            "--help" | "-h" => {
                print_usage();
                return;
            }
            other => {
                eprintln!("a72-build-windows: unknown argument {other} (--help shows usage)");
                std::process::exit(1);
            }
        }
        i += 1;
    }
    if list {
        print_usage();
        return;
    }
    let selection =
        match afraim72_tools::build_steps::select_steps(only.as_deref(), from.as_deref()) {
            Ok(sel) => sel,
            Err(msg) => {
                eprintln!("a72-build-windows: {msg}");
                std::process::exit(1);
            }
        };
    let ws_root = std::env::current_dir().unwrap_or_else(|e| {
        eprintln!("a72-build-windows: cannot read the current directory: {e}");
        std::process::exit(1);
    });
    if !ws_root.join("Cargo.toml").is_file() {
        eprintln!(
            "a72-build-windows: run from the workspace root (no Cargo.toml at {})",
            ws_root.display()
        );
        std::process::exit(1);
    }
    let only_flag = only.is_some();
    let mut ctx = afraim72_tools::build_steps::RunCtx::new(ws_root, report);
    let code = afraim72_tools::build_steps::run_selected(&mut ctx, &selection, only_flag);
    std::process::exit(code);
}
