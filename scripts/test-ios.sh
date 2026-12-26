#!/usr/bin/env bash
# Runs the tests of a Swift package on the first available iPhone or iPad Simulator (ADR-048).
# Run scripts/build-swift-core.sh first.
#     scripts/test-ios.sh app/ChaozCore ChaozCore
# Options after the scheme go to xcodebuild, for example the editor tests in release, one at a time:
#     scripts/test-ios.sh app/ChaozEditor ChaozEditor -configuration Release ENABLE_TESTABILITY=YES -parallel-testing-enabled NO
# CHAOZ_SIMULATOR picks the first Simulator whose name starts with it (default iPhone), for example
# CHAOZ_SIMULATOR=iPad.
set -euo pipefail
cd "$(dirname "$0")/.."
PKG="$1"
SCHEME="$2"
shift 2
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
SIM=$(xcrun simctl list devices available -j | CHAOZ_SIMULATOR="${CHAOZ_SIMULATOR:-iPhone}" python3 -c '
import json, os, sys
devs = [d for r, ds in json.load(sys.stdin)["devices"].items() if ".iOS-" in r for d in ds]
print(next(d["udid"] for d in devs if d["name"].startswith(os.environ["CHAOZ_SIMULATOR"])))')
echo "Simulator: $SIM"
cd "$PKG"
xcodebuild test -scheme "$SCHEME" -destination "id=$SIM" -derivedDataPath "${TMPDIR:-/tmp}/chaoz-ios-test" "$@"
