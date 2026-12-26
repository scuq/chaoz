#!/usr/bin/env bash
# Builds the core for macOS, iOS, and the iOS Simulator on Apple silicon, and the Swift package
# app/ChaozCore (ADR-003, ADR-048).
# Output: app/ChaozCore/ChaozFFI.xcframework and app/ChaozCore/Sources/ChaozCore/chaoz_ffi.swift.
# Both are generated: they are not in git. Run this script after each change of ffi/ or core/.
# CHAOZ_MAC_ONLY=1 builds only the macOS slice, for a faster build of the Mac app.
set -euo pipefail
cd "$(dirname "$0")/.."

export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export MACOSX_DEPLOYMENT_TARGET=27.0
export IPHONEOS_DEPLOYMENT_TARGET=27.0
MAC=aarch64-apple-darwin
TARGETS=("$MAC")
if [ "${CHAOZ_MAC_ONLY:-}" != 1 ]; then
    TARGETS+=(aarch64-apple-ios aarch64-apple-ios-sim)
fi
# The standard library for iOS comes from rustup: Rust from Homebrew has only the host target.
if [ "${CHAOZ_MAC_ONLY:-}" != 1 ] && command -v rustup >/dev/null; then
    PATH="$(dirname "$(rustup which cargo)"):$PATH"
    rustup target add --toolchain "$(rustup show active-toolchain | cut -d' ' -f1)" "${TARGETS[@]}" >/dev/null
fi
GEN=target/uniffi-swift
PKG=app/ChaozCore

for t in "${TARGETS[@]}"; do
    cargo build --release -p chaoz-ffi --target "$t"
done
rm -rf "$GEN"
mkdir -p "$GEN/headers"
cargo run --quiet --release -p chaoz-ffi --bin uniffi-bindgen -- \
    generate --library "target/$MAC/release/libchaoz_ffi.dylib" --language swift --out-dir "$GEN"
cp "$GEN/chaoz_ffiFFI.h" "$GEN/headers/"
cp "$GEN/chaoz_ffiFFI.modulemap" "$GEN/headers/module.modulemap"

LIBS=()
for t in "${TARGETS[@]}"; do
    LIBS+=(-library "target/$t/release/libchaoz_ffi.a" -headers "$GEN/headers")
done
rm -rf "$PKG/ChaozFFI.xcframework"
xcodebuild -quiet -create-xcframework "${LIBS[@]}" -output "$PKG/ChaozFFI.xcframework"
cp "$GEN/chaoz_ffi.swift" "$PKG/Sources/ChaozCore/chaoz_ffi.swift"
echo "built $PKG for ${TARGETS[*]}"
