---
id: F116
title: iOS: a TestFlight build from scripts/build-ios.sh
status: done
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
scripts/build-ios.sh builds the core and the editor page, archives the app with its share and widget extensions, checks the signature, the App Group, the privacy manifests, the icon, and the version of the exported app, and uploads it to App Store Connect with team 6X9SR4MVJ7. The workflow ios.yml runs it on the image xcode-27 on each push to main that changes the app, the core, or the editor; run 52475866194 uploaded chaoz 0.1.22 (build 189). The version is the app version of scripts/version.py and the build number the count of commits. The app has the icon from Chaoz.svg (AppIcon.svg, scripts/ios-icon.mjs) and a privacy manifest in each bundle. README.md tells how to build and install the iOS app. The owner installed the build from TestFlight.
