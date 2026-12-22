#!/usr/bin/env bash
# Builds examples/sandbox for the iOS simulator, installs and launches it, and
# reads the StoreKit probe report the app writes to its storage.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
APP_DIR="$ROOT/examples/sandbox"
BUNDLE_ID="dev.nsh.storekit.demo"
NSH="${NSH:-}"
if [ -z "$NSH" ]; then
  if [ -x /Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh ]; then
    NSH=/Volumes/GILBERT/workspaces/rust/nsh/target/debug/nsh
  else
    NSH=nsh
  fi
fi
EXPECTED_PRODUCTS="${EXPECTED_PRODUCTS:-pro_unlock,coins_100,pro_monthly}"
DEVICE="${1:-${SIMULATOR:-}}"

if ! xcrun simctl list devices >/dev/null 2>&1; then
  echo "xcrun simctl is not available; install Xcode first" >&2
  exit 2
fi

if [ -z "$DEVICE" ]; then
  DEVICE=$(xcrun simctl list devices booted | sed -n 's/^ *\(.*\) (Booted)$/\1/p' | head -1)
fi
if [ -z "$DEVICE" ]; then
  DEVICE=$(xcrun simctl list devices available | sed -n 's/^ *\(iPhone[^(]*\) (.*$/\1/p' | head -1)
  if [ -z "$DEVICE" ]; then
    echo "no iOS simulator found; create one in Xcode first" >&2
    exit 2
  fi
  echo "booting simulator: $DEVICE"
  xcrun simctl boot "$DEVICE"
  xcrun simctl bootstatus "$DEVICE" -b
fi
echo "using simulator: $DEVICE"

echo "packaging examples/sandbox..."
(cd "$APP_DIR" && "$NSH" package --target ios-simulator)
APP=$(find "$APP_DIR/.nsh/out" -maxdepth 1 -name '*.app' | head -1)
if [ -z "$APP" ]; then
  echo "package did not produce a .app in $APP_DIR/.nsh/out" >&2
  exit 1
fi

echo "installing $APP"
# A fresh data container keeps an old probe report from looking current.
xcrun simctl uninstall "$DEVICE" "$BUNDLE_ID" >/dev/null 2>&1 || true
xcrun simctl install "$DEVICE" "$APP"
xcrun simctl launch --terminate-running-process "$DEVICE" "$BUNDLE_ID"

DATA=$(xcrun simctl get_app_container "$DEVICE" "$BUNDLE_ID" data)
STORAGE_DIR="$DATA/Library/Application Support/nsh/$BUNDLE_ID"
echo "waiting for probe report in $STORAGE_DIR"
for _ in $(seq 1 60); do
  if python3 "$ROOT/scripts/sandbox_report.py" "$STORAGE_DIR" >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

if ! python3 "$ROOT/scripts/sandbox_report.py" "$STORAGE_DIR" >/dev/null 2>&1; then
  echo "report not found; launch the app manually and check the simulator console" >&2
  exit 1
fi

EXPECTED_PRODUCTS="$EXPECTED_PRODUCTS" python3 "$ROOT/scripts/sandbox_report.py" "$STORAGE_DIR" --check

cat <<EOF

Installed and running $BUNDLE_ID on $DEVICE.
The app is on screen for interactive purchase checks (Sandbox account must be signed in):
  - tap Buy for a product, confirm the system sheet, then check the purchase row
  - tap Restore (sync) and verify entitlements
  - tap Finish on an unfinished transaction
The app writes sandboxLastPurchase / sandboxLastUpdate to:
  $STORAGE_DIR/storage.log (and storage.json after flush)

EOF
