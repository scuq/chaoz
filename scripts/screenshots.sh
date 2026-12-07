#!/bin/sh
# Makes the pictures of the README in docs/screenshots: the app and the web client with the
# example notes of docs/screenshots/examples.json, a text note and an outline, in the dark theme.
#
#   scripts/screenshots.sh
#
# Needs target/app/chaoz.app (scripts/build-app.sh, SIGN_IDENTITY=- is enough), the build of
# the web client (web/app/build.sh), and Chrome for Playwright. The app runs in snapshot mode
# (CHAOZ_SNAPSHOT): no sync and no global key. The App Sandbox lets it open only files in
# ~/Library/Application Support/chaoz, so the example store is in its folder screens/, next to
# the store of the user, which the script does not touch.
set -eu
cd "$(dirname "$0")/.."
cargo build --release -q -p chaoz-cli
work="$HOME/Library/Application Support/chaoz/screens"
rm -rf "$work"
mkdir -p "$work/shots"
scripts/example-store.py target/release/chaoz "$work/ex.db"
CHAOZ_STORE="$work/ex.db" CHAOZ_SNAPSHOT="$work/shots" target/app/chaoz.app/Contents/MacOS/Chaoz
(cd web/app && node test/screenshots.mjs "$work/shots")
cp "$work/shots/main-dark.png" "$work/shots/outline-dark.png" \
   "$work/shots/web-main-dark.png" "$work/shots/web-outline-dark.png" docs/screenshots/
rm -rf "$work"
echo "pictures in docs/screenshots"
