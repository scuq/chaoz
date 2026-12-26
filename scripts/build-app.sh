#!/bin/sh
# Builds target/app/chaoz.app: the app, the fonts, and the command-line tool, signed with the
# Developer ID of the team, with the hardened runtime (ADR-016).
#
#   scripts/build-app.sh            sign with the Developer ID identity in the keychain
#   SIGN_IDENTITY=- scripts/...     sign with no identity, for a local test
#
# Notarize the result with scripts/notarize.sh.
set -eu
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export MACOSX_DEPLOYMENT_TARGET=27.0
IDENTITY="${SIGN_IDENTITY:-Developer ID Application: Stefan Nistelberger (6X9SR4MVJ7)}"
# The version of the app is in app/Chaoz/VERSION (ADR-032).
VERSION="${VERSION:-$(cat app/Chaoz/VERSION)}"
BUILD="$(git rev-list --count HEAD)"

# The Mac app needs only the macOS slice of the core.
CHAOZ_MAC_ONLY=1 scripts/build-swift-core.sh
# The page of the note editor (ADR-041): the editor of the web client for the WebEditor.
(cd web/app && { [ -d node_modules ] || npm ci; } && node scripts/build-mac-editor.mjs)
swift build -c release --package-path app/Chaoz --product Chaoz
cargo build --release -p chaoz-cli --target aarch64-apple-darwin

APP=target/app/chaoz.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/Fonts" "$APP/Contents/Helpers"
cp app/Chaoz/.build/release/Chaoz "$APP/Contents/MacOS/Chaoz"
cp target/aarch64-apple-darwin/release/chaoz "$APP/Contents/Helpers/chaoz"
cp app/Chaoz/Resources/Fonts/* "$APP/Contents/Resources/Fonts/"
cp app/Chaoz/Resources/Chaoz.icns "$APP/Contents/Resources/"
# The chime of a reminder (F107).
cp app/Chaoz/Resources/Reminder.wav "$APP/Contents/Resources/"
# The resources of the editor: the page of the WebEditor.
cp -R app/Chaoz/.build/release/ChaozEditor_ChaozEditor.bundle "$APP/Contents/Resources/"
# WebEditor.pageURL finds the page in one of these two layouts of the bundle.
EDITOR="$APP/Contents/Resources/ChaozEditor_ChaozEditor.bundle"
if [ ! -f "$EDITOR/WebEditor/index.html" ] && [ ! -f "$EDITOR/Contents/Resources/WebEditor/index.html" ]; then
    echo "error: no WebEditor/index.html in $EDITOR" >&2
    exit 1
fi
sed -e "s/__VERSION__/$VERSION/" -e "s/__BUILD__/$BUILD/" app/Chaoz/Bundle/Info.plist > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" > /dev/null

# Inside first: the tool, then the app.
# The tool has no sandbox and no entitlements (ADR-016).
codesign --force --timestamp --options runtime --identifier at.73c.chaoz.cli \
    --sign "$IDENTITY" "$APP/Contents/Helpers/chaoz"
codesign --force --timestamp --options runtime \
    --entitlements app/Chaoz/Bundle/Chaoz.entitlements --sign "$IDENTITY" "$APP"
codesign --verify --strict --deep "$APP"
echo "built $APP ($VERSION, build $BUILD)"
