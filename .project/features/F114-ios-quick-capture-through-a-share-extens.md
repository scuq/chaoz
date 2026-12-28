---
id: F114
title: iOS: quick capture through a share extension, a widget, a Control Center control, and the Action button
status: done
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozMobile/, app/ChaozShared/Sources/ChaozShared/QuickCapture.swift, app/ChaozShared/Tests/ChaozSharedTests/QuickCaptureTests.swift, app/ChaozShared/Sources/ChaozShared/SyncController.swift, scripts/ios-project.py, README.md]
---

## Goal
A user captures a thought or a link on the phone in one or two taps (principle 2).

## Requirements
- A share extension takes text, URLs, and images and writes them to the inbox of the shared store.
- An App Intent New note backs a widget, a Control Center control, and the Action button. It opens the app with a new note and the keyboard up.
- The share extension and the app write to the store at the same time with no error.

## Acceptance
The share extension (ChaozShare, ChaozShareViewController of the package ChaozCapture) saves text, web addresses, and images (HEIC as JPEG) as one new note at the top through QuickCapture of ChaozShared. The App Intent New Note backs the widget, the Control Center control, and the Action button through ChaozShortcuts, and opens the app with a new note and the keyboard up. QuickCaptureTests write 200 notes from two handles at once with no error; CaptureTests read shared items and take a New Note request on an iPhone and an iPad Simulator. The owner tested on the iPhone: shares from Safari, Photos, and text; the widget; the control; the Action button; and a share while the app was open.
