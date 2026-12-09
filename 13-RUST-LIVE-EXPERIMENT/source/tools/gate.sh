#!/usr/bin/env bash
# gate.sh — the Rust tree gate (fmt + clippy -D warnings + cargo test).
# Usage: tools/gate.sh [logfile]   (default: cache/qa/gate-<ts>.log)
set -u -o pipefail
cd "$(dirname "$0")/.."
LOG="${1:-cache/qa/gate-$(date -u +%Y%m%dT%H%M%SZ).log}"
mkdir -p "$(dirname "$LOG")"
{
  echo "==== AFRAIM72 Rust gate — $(date -u +%Y-%m-%dT%H:%M:%SZ) ===="
  echo "\$ cargo fmt --check"
  cargo fmt --check 2>&1 | head -60
  FMT=$?
  echo "fmt exit: $FMT"
  echo "\$ cargo clippy --all-targets -- -D warnings"
  cargo clippy --all-targets -- -D warnings 2>&1 | tail -40
  CLIPPY=$?
  echo "clippy exit: $CLIPPY"
  echo "\$ cargo test"
  cargo test 2>&1 | grep -E "test result|Running|error"
  TEST=$?
  echo "test exit: $TEST"
} >>"$LOG" 2>&1

FMT=$(grep -c "fmt exit: 0" "$LOG" || true)
CLIPPY=$(grep -c "clippy exit: 0" "$LOG" || true)
FAIL=$(grep -cE "test result: FAILED|error\[|error:" "$LOG" || true)
{
echo "---- gate summary ($LOG) ----"
echo "fmt-ok=$FMT clippy-ok=$CLIPPY test-failures=$FAIL"
if [ "$FMT" -ge 1 ] && [ "$CLIPPY" -ge 1 ] && [ "$FAIL" -eq 0 ]; then
  echo "gate: PASS"
else
  echo "gate: FAIL"
fi
} | tee -a "$LOG"
if [ "$FMT" -ge 1 ] && [ "$CLIPPY" -ge 1 ] && [ "$FAIL" -eq 0 ]; then
  exit 0
else
  exit 1
fi
