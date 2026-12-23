#!/usr/bin/env bash
# Runs the StoreKit Testing refund/revocation test on an iOS simulator.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
PROJECT_DIR="$ROOT/tests/storekit-test"
DERIVED="$ROOT/.nsh/storekit-refund-test"
SCHEME="StoreKitRefundTests"

if ! command -v xcodegen >/dev/null 2>&1; then
  echo "xcodegen is required (brew install xcodegen)" >&2
  exit 2
fi
if ! xcrun simctl list devices >/dev/null 2>&1; then
  echo "Xcode and an iOS simulator runtime are required" >&2
  exit 2
fi

DEVICE="${1:-${SIMULATOR:-}}"
if [ -z "$DEVICE" ]; then
  DEVICE=$(xcrun simctl list devices available | sed -n 's/^ *\(iPhone[^(]*\) (.*$/\1/p' | head -1)
fi
if [ -z "$DEVICE" ]; then
  echo "no iPhone simulator found; create one in Xcode first" >&2
  exit 2
fi
echo "using simulator: $DEVICE"

(cd "$PROJECT_DIR" && xcodegen generate >/dev/null)
LOG="$DERIVED/test.log"
mkdir -p "$DERIVED"
if ! xcodebuild test \
  -project "$PROJECT_DIR/StoreKitRefundTests.xcodeproj" \
  -scheme "$SCHEME" \
  -destination "platform=iOS Simulator,name=$DEVICE" \
  -derivedDataPath "$DERIVED" > "$LOG" 2>&1; then
  echo "xcodebuild test failed; last log lines:" >&2
  tail -80 "$LOG" >&2
  exit 1
fi
grep -E "Test Case|Test Suite" "$LOG" | tail -10 || true
