---
id: F112
title: iOS: the app shell for iPhone and iPad with sidebar, note list, search, and editor
status: planned
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozMobile/]
---

## Goal
A user reads, finds, and edits notes and outlines on an iPhone and an iPad.

## Requirements
- app/ChaozMobile has an Xcode project for the app bundle, the extensions, and the archive. The code is in Swift packages.
- SwiftUI NavigationSplitView: sidebar (all notes, Todo, AI Todo, tags), note list with search, and the editor. Three columns on iPad, a stack on iPhone.
- The noir look of principle 6, with the fonts of app/Chaoz/Resources/Fonts.
- The store is in the App Group container in the iOS form.
- On iPad, a hardware keyboard has the keys of the Mac app through UIKeyCommand (principle 5).
- xcodebuild test passes on an iPhone and an iPad Simulator.
- From F110, by hand on the iPhone in this app: touch selection and the handles, the iOS keyboard with autocorrect, dictation, and one input method with marked text (for example Japanese), in a text note and in an outline row with the outline bar.

## Acceptance
