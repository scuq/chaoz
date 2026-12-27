---
id: F110
title: iOS: WebEditor runs on UIKit with a bar of outline commands above the keyboard
status: in_progress
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozEditor/, web/app/scripts/build-mac-editor.mjs, scripts/test-ios.sh, scripts/test-ios-device.sh, .github/workflows/app.yml, .claude/skills/codemirror-editor/SKILL.md, README.md]
---

## Goal
The editor and the outliner of the Mac app run on iOS, with no second implementation. This is the go/no-go spike of ADR-048.

## Requirements
- WebEditor.swift and NoteEditor.swift have AppKit and UIKit parts behind os checks. The rest of the code is shared.
- The page has an iOS host (web/app/src/host/ios.js or a platform flag in mac.js), built by web/app/scripts/build-mac-editor.mjs.
- A bar above the keyboard has the outline commands that a touch keyboard does not have: indent, outdent, move up, move down, check, collapse.
- The page reloads and restores the text and the selection after iOS kills the web view.
- Measure on the Simulator and on a device: the protocol tests of WebEditor and WebOutline, the budgets of principle 1, touch selection, the iOS keyboard, and one input method.

## Acceptance
