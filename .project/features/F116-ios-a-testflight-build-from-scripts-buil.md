---
id: F116
title: iOS: a TestFlight build from scripts/build-ios.sh
status: planned
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [scripts/build-ios.sh, scripts/ios-icon.mjs, scripts/ios-project.py, .github/workflows/ios.yml, app/ChaozMobile/, README.md]
---

## Goal
The owner installs each build on an iPhone and an iPad through TestFlight.

## Requirements
- scripts/build-ios.sh builds the core and the editor page, archives with xcodebuild, and uploads to App Store Connect with team 6X9SR4MVJ7.
- The version comes from scripts/version.py, as for the Mac app.
- The app has the icon from Chaoz.svg and a privacy manifest.
- README.md tells how to build and install the iOS app.

## Acceptance
