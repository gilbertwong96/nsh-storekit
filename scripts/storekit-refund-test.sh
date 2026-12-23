#!/usr/bin/env bash
# Runs the StoreKit Testing refund/revocation test on macOS.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
PROJECT_DIR="$ROOT/tests/storekit-test"
DERIVED="$ROOT/.nsh/storekit-refund-test"
SCHEME="StoreKitRefundTests"

if ! command -v xcodegen >/dev/null 2>&1; then
  echo "xcodegen is required (brew install xcodegen)" >&2
  exit 2
fi
(cd "$PROJECT_DIR" && xcodegen generate >/dev/null)
LOG="$DERIVED/test.log"
mkdir -p "$DERIVED"
if ! xcodebuild test \
  -project "$PROJECT_DIR/StoreKitRefundTests.xcodeproj" \
  -scheme "$SCHEME" \
  -destination "platform=macOS" \
  -derivedDataPath "$DERIVED" > "$LOG" 2>&1; then
  echo "xcodebuild test failed; last log lines:" >&2
  tail -80 "$LOG" >&2
  exit 1
fi
grep -E "Test Case|Test Suite" "$LOG" | tail -10 || true
