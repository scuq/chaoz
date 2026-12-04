#!/bin/sh
# Sends target/app/chaoz.app to Apple for notarization, staples the ticket, and makes
# target/app/chaoz.zip.
#
# With an App Store Connect API key (as on GitHub):
#   ASC_KEY_PATH=key.p8 ASC_KEY_ID=... ASC_ISSUER_ID=... scripts/notarize.sh
# With a profile in the keychain (see "xcrun notarytool store-credentials"):
#   NOTARY_PROFILE=chaoz scripts/notarize.sh
set -eu
cd "$(dirname "$0")/.."
APP=target/app/chaoz.app
ZIP=target/app/chaoz.zip
ditto -c -k --keepParent "$APP" "$ZIP"
if [ -n "${NOTARY_PROFILE:-}" ]; then
    xcrun notarytool submit "$ZIP" --keychain-profile "$NOTARY_PROFILE" --wait
else
    xcrun notarytool submit "$ZIP" --key "$ASC_KEY_PATH" --key-id "$ASC_KEY_ID" --issuer "$ASC_ISSUER_ID" --wait
fi
xcrun stapler staple "$APP"
rm "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
spctl --assess --type execute --verbose "$APP"
echo "notarized $ZIP"
