---
id: ADR-003
title: UniFFI connects the native apps to the Rust core
status: accepted
date: 2026-12-04
tags: [core, ffi, app]
superseded_by:
files: [docs/principles.md]
---

## Context
Each native app calls the one Rust core (fixed decision "Rust core and native apps"). The open question in docs/principles.md was how Swift calls the core.
The options were UniFFI, a C interface written by hand (for example with cbindgen), and swift-bridge.
swift-bridge supports Swift only, so Android would need a second solution.
A C interface by hand is the fastest, but each side of each function is written and kept by hand.
UniFFI is a tool from Mozilla that generates Swift and Kotlin code from marks in the Rust code. Generators from other parties exist for more languages, for example C#.
Each call through UniFFI copies strings and structs. This takes microseconds.

## Decision
The core exports its interface with UniFFI, with the proc-macro marks in the Rust code and no separate interface file.
The macOS app links the core as a library and calls it in the same process through the generated Swift code.
Later apps use the generated code for their language from the same interface.
A key press in the editor never calls the core. The editor holds the text in Swift and saves to the core in the background.
The sync tells the app about changes through a callback interface that the app implements.
A hot path that fails a budget of principle 1 because of the copies can get a function in C, written by hand, next to UniFFI.

## Consequences
The core has one interface for the app, the command-line tool, and the later platforms.
The build of the macOS app has a step that makes the Swift code and the library of the core.
The interface uses types that UniFFI can carry: records, enums, errors, objects, and callbacks.
Large data, such as the text of a long note, crosses the interface only on open and on save, so the copies stay out of the typing path.
A change to the interface makes a new build of each app necessary, because the generated code must match the core.
