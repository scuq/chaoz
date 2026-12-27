---
id: F111
title: iOS: the logic that both apps use moves to the package ChaozShared
status: done
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozShared/, app/Chaoz/, .github/workflows/app.yml, README.md]
---

## Goal
Both apps use one copy of the logic that needs no AppKit or UIKit.

## Requirements
- A new package app/ChaozShared holds PaletteModel, Endpoints, History, the sync scheduler from Sync.swift without NSWorkspace, and StoreWatcher where it does not need AppKit.
- The Mac app imports ChaozShared, and its tests pass with no change in behavior.
- ChaozShared builds for macOS and iOS, and its tests run on both.

## Acceptance
On 2026-12-27. The new package app/ChaozShared (macOS 27 and iOS 27, on ChaozCore) holds the logic with no AppKit. Moved as they were: StoreWatcher, NotePreview, NoteParts, Reminders with ReminderPlan, HelpText, SidebarEntry and SidebarNode. Split from their windows: EndpointText and EndpointFormError, and HistoryText.title; HistoryText.body stays in the Mac app as an extension with NSFont. SyncController takes a SyncPlatform (the device name, the device in the texts, how to open a URL, and the wake notification). SyncPlatform.mac gives the old values, so the texts and the behavior of the Mac do not change. PaletteModel takes PaletteCommand values (title, menu, key, source, and an action). The Mac app makes them from its menus in PaletteMenu.swift. The Mac app imports ChaozShared. swift build -c release of app/Chaoz passes. Tests: the Mac app 24/24. ChaozShared 21/21 on macOS, on the iPhone 17 Simulator, and on an iPad Simulator. These are the 15 tests that moved, with their text unchanged, and 6 new tests of PaletteModel and SyncController. CI runs ChaozShared on macOS and the Simulator. The file lists of 14 done records point to the new paths. The project suite of pmm passed. Before that, it failed once on two flaky tests outside this change: AddrInUse in server/tests/admin.rs, and one Firefox benchmark of the web client (gate 18 ms, budget 16 ms; Chromium 3.9 ms, WebKit 5.0 ms).
