---
id: F003
title: Core interface for the apps through UniFFI
status: done
phase: P01
tags: [core, ffi]
decisions: [ADR-003, ADR-013]
files: [ffi/, app/ChaozCore/, scripts/build-swift-core.sh, Cargo.toml, .gitignore, README.md]
---

## Goal
The macOS app calls the core in the same process through generated Swift code (ADR-003).

## Requirements
- The core exports its interface with the UniFFI proc-macro marks.
- A build step makes the Swift package with the library of the core and the generated code.
- A callback interface tells the app about changes in the store.
- No call to the core for each key press: the editor saves in the background.
- The interface includes maintain and optimize (ADR-013).
- Bundle identifier at.73c.chaoz, App Group group.6X9SR4MVJ7.at.73c.chaoz (ADR-007).

## Acceptance
- scripts/build-swift-core.sh builds the Rust library (aarch64, macOS 27), generates the Swift code with UniFFI 0.33 from the proc-macro marks in ffi/, and makes app/ChaozCore/ChaozFFI.xcframework. The generated files are not in git.
- swift test --package-path app/ChaozCore passes: Swift opens a store, creates items, saves a splice with UTF-16 offsets, searches with the position of the match, sets a task state, deletes and restores, and calls maintain; the StoreObserver callback gets the changed ids; core errors arrive as ChaozError cases (BadId, Cycle).
- ChaozStore is safe from any thread (one Mutex); maintain and optimize are in the interface (ADR-013); StoreLocation gives the App Group group.6X9SR4MVJ7.at.73c.chaoz and the bundle identifier at.73c.chaoz (ADR-007).
- The macOS app itself is F009; this acceptance uses the Swift package tests. The test command of pmm now runs the cargo tests, the build script, and the Swift tests.
