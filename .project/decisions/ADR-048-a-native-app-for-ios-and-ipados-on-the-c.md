---
id: ADR-048
title: A native app for iOS and iPadOS on the core and WebEditor
status: accepted
date: 2026-12-26
tags: [app, ios, sync]
superseded_by:
files: [app/ChaozMobile/, app/ChaozShared/, docs/principles.md]
---

## Context
ADR-010 gives each platform a native interface on the same core. ADR-034 made the web client the interface for iOS, because only macOS had a native app. Since then, ADR-041 and ADR-042 moved the editor and the outliner of the Mac app into the page of the web client in a WKWebView (WebEditor), so a native shell gets the editor with no second implementation. A browser cannot do quick capture from other apps, a widget, a Control Center control, or local reminders with a sound. On 2026-12-26 the owner asked for a native app for iPhone and iPad with notes, outlines, sync, quick capture, and reminders, distributed through TestFlight.

## Decision
- This decision replaces the part of ADR-034 that makes the web client the interface for iOS. The web client stays the interface for Windows, Linux, and Android, and it still runs in Safari on iOS.
- chaoz has one native app for iPhone and iPad (app/ChaozMobile), in SwiftUI, on the Rust core through UniFFI (ADR-003). The iPad has three columns (sidebar, list, note), and the iPhone collapses them to a stack.
- The editor and the outliner are WebEditor (ADR-041, ADR-042) in a WKWebView on UIKit. A feature of a note is still built once, in web/app/src.
- Logic with no dependency on AppKit or UIKit moves to the package app/ChaozShared, which both apps use.
- The store is in the App Group container in the iOS form, which the app, the share extension, and the widget share (this is a consequence of ADR-015 for iOS). The tokens are in the data-protection keychain with an access group for the extensions.
- iOS cannot listen on a loopback port, so the sign-in of the iOS app uses ASWebAuthenticationSession with the redirect chaoz://callback. The server accepts this redirect for the client registration of ADR-028.
- Sync runs at launch, on the return to the foreground, on the live channel while the app is active, and in BGAppRefreshTask. iOS gives no sync while the app is closed beyond that.
- Reminders are local notifications from the dated tasks of the store, scheduled again after each sync.
- The first distribution is TestFlight with team 6X9SR4MVJ7. The app bundle, the extensions, and the archive need an Xcode project, and the code stays in Swift packages.
- The budgets of principle 1 apply on the device.

## Consequences
The build of the core makes three slices: macOS, iOS, and the iOS Simulator. The sync crate uses security-framework on each Apple platform. The sign-in of the sync crate gets a step to begin and a step to finish for a redirect that the app receives itself. The server must test the custom-scheme redirect. Each function of the Mac app shell that is not in the shared package must be built again in SwiftUI. A touch keyboard has no keys for the outline commands, so the iOS editor gets a bar above the keyboard. Open, to measure first in the WebEditor spike on iOS: touch input, the iOS keyboard, and input methods in CodeMirror, and the reload of a WKWebView that iOS killed under memory pressure.
