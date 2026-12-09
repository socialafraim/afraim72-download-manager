//! `a72-webview2-check` — thin CLI over the `AFRAIM72-Setup.iss [Code]` port
//! ([`afraim72_tools::webview2`]). The PascalScript `InitializeSetup` warns and NEVER
//! blocks (`Result := True` in every path); this tool mirrors exactly that contract:
//!
//! - exit 0 in EVERY case — absence of WebView2 neither prevents nor interrupts
//!   anything (the CLI and WebUI surfaces do not need it; only the future desktop
//!   shell would);
//! - when the probe says "not installed", the EXACT bilingual warning message of the
//!   `.iss` (English + Arabic paragraphs + the Evergreen URL) is printed to stdout;
//! - when a documented EdgeUpdate key answers, the key is printed instead.
//!
//! Honesty on non-Windows hosts (documented in the library module): there is no
//! Windows registry to ask, so [`afraim72_tools::webview2::real_probe`] always returns
//! `false` here — the tool behaves exactly like `InitializeSetup` meeting a machine
//! without WebView2: it prints the warning and continues (exit 0). It never claims
//! Windows registry facts it cannot measure.
//!
//! Flags: `--keys` prints the three documented EdgeUpdate key paths; `--help` usage.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("usage: a72-webview2-check [--keys]");
        println!("mirrors the Setup.iss [Code] InitializeSetup contract: probe the three documented EdgeUpdate client keys; on absence print the exact bilingual warning and exit 0 (warning-only, never blocking).");
        println!("--keys prints the three documented key paths (HKEY_LOCAL_MACHINE\\…, HKEY_CURRENT_USER\\…).");
        return;
    }
    if args.iter().any(|a| a == "--keys") {
        println!(
            "documented WebView2 EdgeUpdate client keys (OR order from the .iss [Code] section):"
        );
        for (root, subkey) in afraim72_tools::webview2::WEBVIEW2_REG_KEYS.iter() {
            println!("  {}", afraim72_tools::webview2::full_key(root, subkey));
        }
        return;
    }
    let installed =
        afraim72_tools::webview2::first_installed_key(&afraim72_tools::webview2::real_probe);
    match installed {
        Some(key) => println!("WebView2 runtime detected at {key} (a72-webview2-check: warning-only tool, nothing is installed or changed)"),
        None => {
            println!("{}", afraim72_tools::webview2::WEBVIEW2_MISSING_WARNING);
            // InitializeSetup: Result := True — the warning never blocks (exit 0).
        }
    }
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use afraim72_tools::webview2;

    /// The thin CLI's decision table, exercised through the same library functions it
    /// calls: absent probe → warning text (never a failure); present probe → the key.
    #[test]
    fn cli_decision_table_matches_initialize_setup() {
        // not installed → the exact warning const is what gets printed, and the
        // contract is exit 0 (checked by reading this main; here the message itself)
        let absent = |_: &str| false;
        assert!(webview2::first_installed_key(&absent).is_none());
        assert!(webview2::WEBVIEW2_MISSING_WARNING
            .starts_with("WebView2 Runtime was not detected on this machine."));
        // installed → the printed line names the first documented key
        let present = |_: &str| true;
        let key = webview2::first_installed_key(&present).expect("a key answers");
        assert!(
            key.starts_with("HKEY_LOCAL_MACHINE\\"),
            "first documented key wins: {key}"
        );
        assert!(webview2::is_webview2_runtime_installed(&present));
    }
}
