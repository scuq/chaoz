---
id: F110
title: iOS: WebEditor runs on UIKit with a bar of outline commands above the keyboard
status: done
phase: P05
tags: [app, ios]
decisions: [ADR-048, ADR-049]
files: [app/ChaozEditor/, web/app/scripts/build-mac-editor.mjs, scripts/test-ios.sh, scripts/test-ios-device.sh, .github/workflows/app.yml, .claude/skills/codemirror-editor/SKILL.md, README.md]
---

## Goal
The editor and the outliner of the Mac app run on iOS, with no second implementation. This is the go/no-go spike of ADR-048.

## Requirements
- WebEditor.swift and NoteEditor.swift have AppKit and UIKit parts behind os checks. The rest of the code is shared.
- The page has an iOS host (web/app/src/host/ios.js or a platform flag in mac.js), built by web/app/scripts/build-mac-editor.mjs.
- A bar above the keyboard has the outline commands that a touch keyboard does not have: indent, outdent, move up, move down, check, collapse.
- The page reloads and restores the text and the selection after iOS kills the web view.
- Measure on the Simulator and on a device: the protocol tests of WebEditor and WebOutline, and the budgets of principle 1. The check by hand of touch selection, the iOS keyboard, and an input method moved to F112, because it needs the app.

## Acceptance
On 2026-12-27, in release. WebEditor.swift and NoteEditor.swift build for macOS and iOS (PlatformView). The page is the same on both platforms: index.html has the viewport tag, and iOS needs no host or flag of its own. On iOS, view is EditorContainer (OutlineBar.swift): the web view and a bar of 7 outline commands (outdent, indent, move up, move down, check, collapse, expand) on keyboardLayoutGuide, shown only with an outline. After the web content process ends, the page loads again with the text, the selection, the modes, and the outline. Results: iPhone microkernelphone17 (iOS 27.2.1, through the host app app/ChaozEditor/DeviceTests and scripts/test-ios-device.sh) 14/14. Open a note of 100,000 words at the start 16.8 ms median, 20.9 ms p99; in the middle 20.6 ms, 29.8 ms (budget 50 ms). The work of a key 1.98 ms median, 4.11 ms p99 (budget 16 ms, ADR-049). The key with the frame 16.68 ms median, 29.85 ms p99, printed only. iPhone 17 and iPad Simulators (iOS 27.3) 14/14 each, with the median rule for the Simulator. Mac 28/28: ContractTests, WebEditorNativeTests, WebOutlineTests, RestoreTests, BenchmarkTests; the key with the frame is 2.9 ms median, 6.3 ms p99. CI runs the Simulator tests without the benchmarks. The check by hand of touch, the keyboard, and an input method moved to F112.
