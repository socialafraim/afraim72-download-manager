#!/usr/bin/env bash
# One gate before every commit. Stops on the first failure, because a red test behind a pipe
# is how a red test reached a bundle once: `cargo test ... | tail` exits with tail's status.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

cargo clippy -p afraim72-native-demo --all-targets -- -D warnings
cargo test -p afraim72-native-demo
node tools/i18n/check.mjs
node tools/i18n/manifest.mjs --check
