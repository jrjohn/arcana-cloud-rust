#!/usr/bin/env sh
# usage: tools/check-tests-ran.sh <output of cargo test>
# Fails when an integration test file (crates/*/tests/*.rs) did not run, or when any test was
# ignored: cargo itself exits 0 in both cases.
set -eu
LOG="${1:?usage: $0 <output of cargo test>}"
cd "$(dirname "$0")/.."
RC=0
for file in crates/*/tests/*.rs; do
    name="$(basename "$file" .rs)"
    # The result line that follows "Running tests/<name>.rs (...)" belongs to that file.
    result="$(awk -v start="Running tests/$name.rs " '
        index($0, start) { found = 1; next }
        found && /^test result:/ { print; found = 0 }' "$LOG")"
    case "$result" in
        "") echo "NOT RUN: $file"; RC=1 ;;
        *" 0 passed"*) echo "NO TEST PASSED: $file"; RC=1 ;;
    esac
done
if grep -E '^test .* \.\.\. ignored' "$LOG"; then echo "IGNORED: the tests listed above"; RC=1; fi
[ "$RC" -ne 0 ] || echo "check-tests-ran: PASS"
exit "$RC"
