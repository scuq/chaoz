#!/usr/bin/env bash
# Builds the core for macOS on Apple silicon and the Swift package app/ChaozCore (ADR-003).
# Output: app/ChaozCore/ChaozFFI.xcframework and app/ChaozCore/Sources/ChaozCore/chaoz_ffi.swift.
# Both are generated: they are not in git. Run this script after each change of ffi/ or core/.
set -euo pipefail
cd "$(dirname "$0")/.."

export MACOSX_DEPLOYMENT_TARGET=27.0
TARGET=aarch64-apple-darwin
REL=target/$TARGET/release
GEN=target/uniffi-swift
PKG=app/ChaozCore

cargo build --release -p chaoz-ffi --target "$TARGET"
rm -rf "$GEN"
mkdir -p "$GEN/headers"
cargo run --quiet --release -p chaoz-ffi --bin uniffi-bindgen -- \
    generate --library "$REL/libchaoz_ffi.dylib" --language swift --out-dir "$GEN"
cp "$GEN/chaoz_ffiFFI.h" "$GEN/headers/"
cp "$GEN/chaoz_ffiFFI.modulemap" "$GEN/headers/module.modulemap"

rm -rf "$PKG/ChaozFFI.xcframework"
xcodebuild -quiet -create-xcframework -library "$REL/libchaoz_ffi.a" -headers "$GEN/headers" \
    -output "$PKG/ChaozFFI.xcframework"
cp "$GEN/chaoz_ffi.swift" "$PKG/Sources/ChaozCore/chaoz_ffi.swift"
echo "built $PKG"
