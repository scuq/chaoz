---
id: F010
title: Global shortcut for quick capture
status: done
phase: P01
tags: [app]
decisions: [ADR-016]
files: [app/Chaoz/Sources/ChaozApp/GlobalKeys.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/Settings.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Tests/ChaozAppTests/GlobalKeyTests.swift, README.md]
---

## Goal
From one global key to the first typed character, the user makes zero decisions (principle 2).

## Requirements
- Two global keys open capture with the focus in the editor, also when the app is in the background: Control-Option-Space, and F4.
- On a keyboard where F1 to F12 are media keys, F4 is fn-F4.
- The user can change or remove each key in the settings.
- The keys use an API that works in the App Sandbox and needs no Accessibility permission (ADR-016).
- The new note needs no title, folder, or tag.

## Acceptance
On 2026-12-05 the owner checked the signed bundle: with chaoz in the background, Control-Option-Space and fn-F4 each opened a new note with the cursor in it; the owner typed at once. After a restart both notes were found with the palette. GlobalKeyTests: the default keys, a key alone is refused, the settings keep a changed and a removed key, macOS accepts the keys with no Accessibility permission, Quick Capture is in the menu and the palette.
