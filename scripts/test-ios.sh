#!/usr/bin/env bash
# Runs the tests of a Swift package on the first available iPhone Simulator (ADR-048).
# Run scripts/build-swift-core.sh first.
#     scripts/test-ios.sh app/ChaozCore ChaozCore
set -euo pipefail
cd "$(dirname "$0")/.."
PKG="$1"
SCHEME="$2"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
SIM=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devs = [d for r, ds in json.load(sys.stdin)["devices"].items() if ".iOS-" in r for d in ds]
print(next(d["udid"] for d in devs if d["name"].startswith("iPhone")))')
cd "$PKG"
xcodebuild test -quiet -scheme "$SCHEME" -destination "id=$SIM" -derivedDataPath "${TMPDIR:-/tmp}/chaoz-ios-test"
