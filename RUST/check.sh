#!/usr/bin/env bash
# One gate before every commit. Stops on the first failure, because a red test behind a pipe
# is how a red test reached a bundle once: `cargo test ... | tail` exits with tail's status.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"

cargo clippy -p afraim72-native-demo --all-targets -- -D warnings
cargo test -p afraim72-native-demo
# The font crate carries the faces themselves, so its own tests (a face that is really a font,
# bold that differs from regular, a family name the face really carries) belong in the gate.
cargo test -p afraim72-fonts
node tools/i18n/check.mjs
node tools/i18n/manifest.mjs --check
