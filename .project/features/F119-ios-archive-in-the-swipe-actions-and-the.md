---
id: F119
title: iOS: Archive in the swipe actions and the menu of a note
status: done
phase: P05
tags: [ios]
decisions: []
files: [app/ChaozMobile/Sources/ChaozMobileUI/NotesModel.swift, app/ChaozMobile/Sources/ChaozMobileUI/RootView.swift, app/ChaozMobile/Sources/ChaozMobileUI/KeyCommands.swift, app/ChaozMobile/Tests/ChaozMobileUITests/NotesModelTests.swift]
---

## Goal
On iPhone and iPad a note goes to the archive as quickly as to the trash: a swipe on a row of the list, the menu of the open note, and Control-Command-A on a keyboard, as in the Mac app. In the Archive list the same action is Move Out of the Archive.

## Requirements

## Acceptance
Met on 2026-12-30: NotesModelTests archiveMovesANoteIntoTheArchiveAndOut on the iPhone Simulator: a swipe archives its row and keeps the open note; Archive on the open note moves it and closes it; the Archive list shows both; the action there takes a note out. All 16 tests of ChaozMobile pass.
