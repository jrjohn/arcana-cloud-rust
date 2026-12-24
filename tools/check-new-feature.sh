#!/usr/bin/env sh
# Proves that tools/new-feature.sh still generates code that compiles and passes its tests.
# Works on a copy, so the working tree is not changed. Two features, because the second one
# must fit next to the first.
set -eu
SRC="$(cd "$(dirname "$0")/.." && pwd)"
COPY="$(mktemp -d)"
trap 'rm -rf "${COPY:?}"' EXIT
tar -C "$SRC" --exclude=./target --exclude=./.git -cf - . | tar -C "$COPY" -xf -
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$SRC/target}"
cd "$COPY"
tools/new-feature.sh Invoice
tools/new-feature.sh PurchaseOrder
cargo check -p arcana-server
OUT="$COPY/test.log"
cargo test --no-fail-fast -p arcana-rest -p arcana-service --lib -- invoice purchase_order > "$OUT" 2>&1 || { cat "$OUT"; exit 1; }
grep '^test result' "$OUT"
# A filter that matches nothing also exits 0; require tests from both features.
grep -q 'invoice.* ok$' "$OUT" && grep -q 'purchase_order.* ok$' "$OUT" || { echo "no generated tests ran"; exit 1; }
echo "new-feature: PASS"
