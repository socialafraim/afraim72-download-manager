//! The live-app seam: does the bridge the app actually ships expose the entry point the
//! screen wiring calls?
//!
//! Two rounds of staged screenshots hid a dead seam: bridge-real.js defined rpc() inside
//! its IIFE and exposed only `window.A72.rpc`, while wiring.js and desktop.js call
//! `window.rpc` — so every control behind those two files rejected with "no rpc" in the
//! running app while every staged screenshot looked fine.
//!
//! This test runs the real files through node in the order index.html loads them and calls
//! what the wiring calls. It fails if `window.rpc` is missing, if the call does not reach
//! `POST /rpc`, or if the engine's answer does not come back to the caller.

use std::path::Path;
use std::process::Command;

#[test]
fn the_live_bridge_exposes_the_entry_point_the_screen_wiring_calls() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let web = manifest.join("..").join("..").join("web");
    let harness = manifest.join("tests").join("web_bridge_seam.js");
    assert!(
        web.join("bridge-real.js").exists(),
        "the web assets are not where this test expects them: {}",
        web.display()
    );

    // A machine without node cannot run this seam test, and passing quietly is exactly how
    // the dead seam survived two rounds of staged review. So: no node, no green.
    let probe = Command::new("node").arg("--version").output();
    let node_works = matches!(&probe, Ok(out) if out.status.success());
    assert!(
        node_works,
        "node is required to check the live bridge seam and is not available here: {:?}",
        probe.err().map(|e| e.to_string())
    );

    let out = Command::new("node")
        .arg(&harness)
        .arg(&web)
        .output()
        .expect("node runs the seam harness");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    println!("{stdout}");
    if !stderr.trim().is_empty() {
        println!("{stderr}");
    }
    assert!(
        out.status.success(),
        "the live bridge seam is broken: window.rpc (the entry point wiring.js and desktop.js call) did not reach the engine.\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
}
