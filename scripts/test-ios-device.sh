#!/usr/bin/env bash
# Runs the tests of ChaozEditor, with the benchmarks of principle 1, on a connected iPhone or iPad
# (F110, ADR-048). A device runs the tests of a Swift package only in an app: the project
# app/ChaozEditor/DeviceTests has an empty host app and the test files of the package.
# The device must be unlocked, with the developer mode on. Signing: team 6X9SR4MVJ7, automatic.
# Run scripts/build-swift-core.sh and node web/app/scripts/build-mac-editor.mjs first.
#     scripts/test-ios-device.sh                 # the first connected device
#     CHAOZ_DEVICE=<udid> scripts/test-ios-device.sh -only-testing:ChaozEditorDeviceTests/BenchmarkTests
set -euo pipefail
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
DEVICE="${CHAOZ_DEVICE:-$(xcrun devicectl list devices -j /dev/stdout -q 2>/dev/null | python3 -c '
import json, sys
for d in json.load(sys.stdin)["result"]["devices"]:
    h = d["hardwareProperties"]
    # devicectl lists the Simulators too: only a physical device that is connected.
    if h.get("reality") == "physical" and h.get("platform") == "iOS" and d.get("connectionProperties", {}).get("tunnelState") == "connected":
        print(h["udid"]); break')}"
[ -n "$DEVICE" ] || { echo "no connected iPhone or iPad" >&2; exit 1; }
echo "device: $DEVICE"
# ENABLE_TESTABILITY and ONLY_ACTIVE_ARCH on the command line reach the targets of the packages too.
xcodebuild test -project app/ChaozEditor/DeviceTests/ChaozEditorDeviceTests.xcodeproj -scheme ChaozEditorDeviceTests \
    -destination "id=$DEVICE" -derivedDataPath "${TMPDIR:-/tmp}/chaoz-ios-device" -allowProvisioningUpdates \
    ENABLE_TESTABILITY=YES ONLY_ACTIVE_ARCH=YES "$@"
