#!/usr/bin/env bash
# Builds the iOS app for App Store Connect (F116, ADR-048): the core and the page of the editor,
# then an archive of the app with the share and the widget extension, an export, checks of the
# exported app, and with UPLOAD=1 the upload to TestFlight. Team 6X9SR4MVJ7.
#
#   scripts/build-ios.sh                       a local build, signed automatically by Xcode
#   UPLOAD=1 scripts/build-ios.sh              the same, and the upload
#
# The workflow .github/workflows/ios.yml signs by hand: it gives the Apple Distribution identity
# in KEYCHAIN and the three App Store profiles of at.73c.chaoz, at.73c.chaoz.share, and
# at.73c.chaoz.widgets in PROFILE_APP, PROFILE_SHARE, and PROFILE_WIDGETS.
#
# Environment:
#   OUT                          the folder of the archive and the .ipa (default target/ios)
#   VERSION, BUILD               default: scripts/version.py get app, and the count of commits
#   PROFILE_APP, PROFILE_SHARE, PROFILE_WIDGETS, KEYCHAIN
#                                the manual signing; all three profiles or none
#   UPLOAD=1                     upload after the checks
#   ASC_KEY, ASC_KEY_ID, ASC_ISSUER_ID
#                                the App Store Connect API key (.p8 path); needed for UPLOAD=1 with
#                                the manual signing, and else optional
# Exit codes: 0 done, 1 a step failed.
set -euo pipefail
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
fail() { echo "build-ios: $1" >&2; exit 1; }

TEAM=6X9SR4MVJ7
OUT="${OUT:-target/ios}"
VERSION="${VERSION:-$(scripts/version.py get app)}"
BUILD="${BUILD:-$(git rev-list --count HEAD)}"
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "version $VERSION is not X.Y.Z"
[[ $BUILD =~ ^[0-9]+$ ]] || fail "build $BUILD is not a number"

manual=0
if [ -n "${PROFILE_APP:-}${PROFILE_SHARE:-}${PROFILE_WIDGETS:-}" ]; then
    manual=1
    for v in PROFILE_APP PROFILE_SHARE PROFILE_WIDGETS; do
        [ -r "${!v:-}" ] || fail "$v is not a readable file"
    done
fi
key=()
if [ -n "${ASC_KEY:-}" ]; then
    [ -r "$ASC_KEY" ] && [ -n "${ASC_KEY_ID:-}" ] && [ -n "${ASC_ISSUER_ID:-}" ] || fail "ASC_KEY needs a readable file, ASC_KEY_ID, and ASC_ISSUER_ID"
    key=(-authenticationKeyPath "$ASC_KEY" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID")
elif [ "${UPLOAD:-}" = 1 ] && [ $manual = 1 ]; then
    fail "UPLOAD=1 with the manual signing needs ASC_KEY, ASC_KEY_ID, and ASC_ISSUER_ID"
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
rm -rf "$OUT"
mkdir -p "$OUT"

# The core for iOS, and the page of the note editor (ADR-041).
scripts/build-swift-core.sh
(cd web/app && { [ -d node_modules ] || npm ci; } && node scripts/build-mac-editor.mjs)

# install copies a profile to where Xcode looks for it, checks its bundle id and that it is an
# App Store profile, and prints its name.
install() {
    local file=$1 want=$2 plist="$work/p.plist" uuid name app
    security cms -D -i "$file" > "$plist" || fail "$file is not a provisioning profile"
    uuid=$(/usr/libexec/PlistBuddy -c 'Print :UUID' "$plist")
    name=$(/usr/libexec/PlistBuddy -c 'Print :Name' "$plist")
    app=$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:application-identifier' "$plist")
    [ "$app" = "$TEAM.$want" ] || fail "$file is for $app, not $TEAM.$want"
    if /usr/libexec/PlistBuddy -c 'Print :ProvisionedDevices' "$plist" > /dev/null 2>&1; then
        fail "$file lists devices, so it is not an App Store profile"
    fi
    [ "$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:get-task-allow' "$plist" 2>/dev/null || echo false)" = false ] \
        || fail "$file allows a debugger, so it is not an App Store profile"
    for dir in "$HOME/Library/MobileDevice/Provisioning Profiles" "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"; do
        mkdir -p "$dir"
        cp "$file" "$dir/$uuid.mobileprovision"
    done
    echo "$name"
}

sign=("DEVELOPMENT_TEAM=$TEAM")
if [ $manual = 1 ]; then
    p_app=$(install "$PROFILE_APP" at.73c.chaoz)
    p_share=$(install "$PROFILE_SHARE" at.73c.chaoz.share)
    p_widgets=$(install "$PROFILE_WIDGETS" at.73c.chaoz.widgets)
    echo "profiles: $p_app, $p_share, $p_widgets"
    sign+=(CODE_SIGN_STYLE=Manual "CODE_SIGN_IDENTITY=Apple Distribution"
           "CHAOZ_PROFILE_APP=$p_app" "CHAOZ_PROFILE_SHARE=$p_share" "CHAOZ_PROFILE_WIDGETS=$p_widgets")
    [ -n "${KEYCHAIN:-}" ] && sign+=("OTHER_CODE_SIGN_FLAGS=--keychain $KEYCHAIN")
else
    sign+=(-allowProvisioningUpdates)
fi

xcodebuild archive -project app/ChaozMobile/App/ChaozMobile.xcodeproj -scheme Chaoz -configuration Release \
    -destination generic/platform=iOS -archivePath "$OUT/chaoz.xcarchive" -derivedDataPath "$work/dd" \
    MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUILD" ${key[@]+"${key[@]}"} "${sign[@]}"

# options writes the export options for one destination: export or upload.
options() {
    local style=automatic profiles=""
    if [ $manual = 1 ]; then
        style=manual
        profiles="<key>signingCertificate</key><string>Apple Distribution</string>
  <key>provisioningProfiles</key>
  <dict>
    <key>at.73c.chaoz</key><string>$p_app</string>
    <key>at.73c.chaoz.share</key><string>$p_share</string>
    <key>at.73c.chaoz.widgets</key><string>$p_widgets</string>
  </dict>"
    fi
    cat > "$work/$1.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key><string>app-store-connect</string>
  <key>destination</key><string>$1</string>
  <key>teamID</key><string>$TEAM</string>
  <key>signingStyle</key><string>$style</string>
  $profiles
  <key>manageAppVersionAndBuildNumber</key><false/>
  <key>uploadSymbols</key><true/>
</dict>
</plist>
EOF
}
allow=()
[ $manual = 1 ] || allow=(-allowProvisioningUpdates)

options export
xcodebuild -exportArchive -archivePath "$OUT/chaoz.xcarchive" -exportPath "$OUT" -exportOptionsPlist "$work/export.plist" \
    ${key[@]+"${key[@]}"} ${allow[@]+"${allow[@]}"}
ipa="$OUT/Chaoz.ipa"
[ -f "$ipa" ] || fail "the export wrote no Chaoz.ipa"

# The checks run on the exported app, which is the one that goes to Apple.
mkdir "$work/ipa"
ditto -x -k "$ipa" "$work/ipa"
appdir="$work/ipa/Payload/Chaoz.app"
[ -d "$appdir" ] || fail "Chaoz.ipa holds no Payload/Chaoz.app"
check() {
    local bundle=$1 ents="$work/ents.plist"
    codesign --verify --strict "$bundle" || fail "the signature of $bundle does not verify"
    codesign -d --entitlements - --xml "$bundle" > "$ents" 2>/dev/null || fail "no entitlements in $bundle"
    [ "$(/usr/libexec/PlistBuddy -c 'Print :get-task-allow' "$ents" 2>/dev/null || true)" != true ] || fail "$bundle allows a debugger"
    /usr/libexec/PlistBuddy -c 'Print :com.apple.security.application-groups:0' "$ents" | grep -qx group.at.73c.chaoz \
        || fail "$bundle is not in the App Group group.at.73c.chaoz"
    [ -f "$bundle/PrivacyInfo.xcprivacy" ] || fail "$bundle has no privacy manifest"
    echo "ok: $(basename "$bundle")"
}
check "$appdir"
check "$appdir/PlugIns/ChaozShare.appex"
check "$appdir/PlugIns/ChaozWidgets.appex"
[ -f "$appdir/Reminder.wav" ] || fail "Chaoz.app has no Reminder.wav"
[ -f "$appdir/Assets.car" ] && /usr/libexec/PlistBuddy -c 'Print :CFBundleIcons:CFBundlePrimaryIcon' "$appdir/Info.plist" > /dev/null 2>&1 \
    || fail "Chaoz.app has no icon"
v=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$appdir/Info.plist")
b=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$appdir/Info.plist")
[ "$v" = "$VERSION" ] && [ "$b" = "$BUILD" ] || fail "Chaoz.app is $v ($b), not $VERSION ($BUILD)"
echo "ok: chaoz $v ($b)"

if [ "${UPLOAD:-}" = 1 ]; then
    options upload
    xcodebuild -exportArchive -archivePath "$OUT/chaoz.xcarchive" -exportPath "$work/upload" \
        -exportOptionsPlist "$work/upload.plist" ${key[@]+"${key[@]}"} ${allow[@]+"${allow[@]}"}
    echo "uploaded chaoz $VERSION ($BUILD) to App Store Connect"
else
    echo "UPLOAD is not 1: no upload"
fi
