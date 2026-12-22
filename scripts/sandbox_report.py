#!/usr/bin/env python3
"""Reads the sandbox smoke report from an app's NSH storage and checks it."""

import json
import os
import sys


def load_state(directory: str) -> dict:
    state: dict = {}
    snapshot = os.path.join(directory, "storage.json")
    if os.path.exists(snapshot):
        with open(snapshot) as handle:
            state = json.load(handle)
    log = os.path.join(directory, "storage.log")
    if os.path.exists(log):
        with open(log) as handle:
            for line in handle:
                line = line.strip()
                if not line:
                    continue
                op = json.loads(line)
                if op[0] == "set":
                    state[op[1]] = op[2]
                elif op[0] == "remove":
                    state.pop(op[1], None)
    return state


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: sandbox_report.py STORAGE_DIR [--check]", file=sys.stderr)
        return 2
    directory = sys.argv[1]
    check = "--check" in sys.argv[2:]
    state = load_state(directory)
    raw = state.get("sandboxReport")
    if not raw:
        return 1
    report = json.loads(raw)
    print(json.dumps(report, ensure_ascii=False, indent=2))
    if not check:
        return 0

    expected = [item for item in os.environ.get("EXPECTED_PRODUCTS", "").split(",") if item]
    failures = []
    if report.get("available") is not True:
        failures.append("available is not true")
    if report.get("canMakePayments") is not True:
        failures.append("canMakePayments is not true")
    if report.get("productsError"):
        failures.append(f"products error: {report['productsError']}")
    found = {item.get("id") for item in report.get("products", [])}
    missing = [item for item in expected if item not in found]
    if missing:
        failures.append(
            "missing products: " + ", ".join(missing) + " (expected " + ", ".join(expected) + ")"
        )
    if report.get("storefrontError"):
        failures.append(f"storefront error: {report['storefrontError']}")
    if failures:
        print("\nFAIL:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        print(
            "\nChecklist: paid apps agreement active, product IDs exact, bundle id matches "
            "App Store Connect, In-App Purchase capability enabled, Sandbox account signed in "
            "in Settings > App Store > Sandbox Account.",
            file=sys.stderr,
        )
        return 1
    print("\nPASS: sandbox probe looks good")
    return 0


if __name__ == "__main__":
    sys.exit(main())
