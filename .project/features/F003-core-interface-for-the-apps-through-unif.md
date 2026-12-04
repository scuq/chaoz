---
id: F003
title: Core interface for the apps through UniFFI
status: planned
phase: P01
tags: [core, ffi]
decisions: [ADR-003, ADR-013]
files: [core/, app/]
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
- The app opens, changes, and searches items through the generated Swift code.
- One build command makes the library and the Swift code from a clean checkout.
