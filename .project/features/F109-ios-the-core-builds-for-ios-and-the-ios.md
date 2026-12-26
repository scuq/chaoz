---
id: F109
title: iOS: the core builds for iOS and the iOS Simulator
status: done
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [scripts/build-swift-core.sh, scripts/build-app.sh, scripts/test-ios.sh, app/ChaozCore/, sync/Cargo.toml, sync/src/vault.rs, ffi/src/lib.rs, .github/workflows/app.yml, README.md]
---

## Goal
The Rust core runs in the iOS app and its extensions.

## Requirements
- scripts/build-swift-core.sh builds aarch64-apple-ios and aarch64-apple-ios-sim as well as macOS, and ChaozFFI.xcframework has the three slices.
- app/ChaozCore/Package.swift has the platform iOS 27.0.
- sync/Cargo.toml uses security-framework for target_vendor apple. The tokens are in the data-protection keychain with an access group, so the extensions can read them.
- The tests of ChaozCore pass on the iOS Simulator, and the Mac app tests still pass.

## Acceptance
scripts/build-swift-core.sh builds ChaozFFI.xcframework with the slices macos-arm64, ios-arm64, and ios-arm64-simulator. It uses the cargo of rustup for the iOS slices, because Rust from Homebrew has only the host target. CHAOZ_MAC_ONLY=1, which scripts/build-app.sh uses, builds only the macOS slice. app/ChaozCore has the platform iOS 27.0. On iOS, StoreLocation puts chaoz.db in the App Group group.at.73c.chaoz, or in Application Support when the signature has no group. The keychain vault of the sync crate builds for each Apple platform. On iOS, the FFI uses the access group 6X9SR4MVJ7.at.73c.chaoz.shared; the Mac keeps its old queries. On 2026-12-27: scripts/test-ios.sh app/ChaozCore ChaozCore passed on the iPhone 17 Simulator (iOS 27.3), and swift test of ChaozCore (4 tests) and of the Mac app (39 tests) passed. cargo test of chaoz-sync, chaoz-ffi, and chaoz-cli passed. CI runs the Simulator tests. Not tested yet: the keychain with the access group on a signed device build. This needs the entitlements of F112.
