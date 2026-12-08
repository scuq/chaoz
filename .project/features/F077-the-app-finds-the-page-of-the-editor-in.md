---
id: F077
title: The app finds the page of the editor in its resources: app 0.1.5 and 0.1.6 stopped at launch
status: done
phase: P01
tags: []
decisions: []
files: [app/ChaozEditor/Sources/ChaozEditor/WebEditor.swift, scripts/build-app.sh]
---

## Goal
The signed app of CI stopped at launch with a trap in Bundle.module. CI builds with the build system of SwiftPM, whose Bundle.module looks only next to chaoz.app and in the build folder of the CI machine, not in Contents/Resources. Since F069 the app makes a WebEditor at launch, so 0.1.5 and 0.1.6 stopped. WebEditor.pageURL now looks in Contents/Resources first, in the flat layout and in the layout with Contents/Resources, and uses Bundle.module only in the tests of the package. build-app.sh stops if the bundle has no page.

## Requirements

## Acceptance
An app built with swift build --build-system native, as CI builds it, packed as build-app.sh packs it, and signed ad hoc, starts and loads the editor page: it ran for 8 seconds with no crash report and no 'no page' log line; the same layout stopped 0.1.6 with a trap in Bundle.module. build-app.sh fails without WebEditor/index.html in the bundle. The tests pass.
