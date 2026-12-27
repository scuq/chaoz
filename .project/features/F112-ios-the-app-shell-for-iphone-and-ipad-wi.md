---
id: F112
title: iOS: the app shell for iPhone and iPad with sidebar, note list, search, and editor
status: done
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozMobile/, app/ChaozShared/Sources/ChaozShared/NoirPalette.swift, app/Chaoz/Sources/ChaozApp/Noir.swift, scripts/ios-project.py]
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
app/ChaozMobile has the Xcode project (scripts/ios-project.py) for the app with the fonts in the bundle, and the code in the package ChaozMobileUI. NavigationSplitView with the sidebar (all notes, Todo, AI Todo, tags), the note list with search, and the WebEditor: three columns on iPad, a stack on iPhone, noir colors from NoirPalette and IBM Plex. The store is in the App Group container. The iPad keyboard has the keys of the Mac app through keyboardShortcut (UIKeyCommand). scripts/test-ios.sh app/ChaozMobile ChaozMobile passes on an iPhone and an iPad Simulator (6 tests each), and the app target builds for the Simulator. The owner tested touch selection, autocorrect, dictation, and marked text on the iPhone in a text note and an outline row.
