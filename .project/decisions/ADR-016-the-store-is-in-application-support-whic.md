---
id: ADR-016
title: The store is in Application Support, which the sandboxed app reaches with a file exception
status: accepted
date: 2026-12-05
tags: [app, macos, distribution, store]
superseded_by:
files: []
---

## Context
ADR-007 put the store in an App Group container that the sandboxed app and the command-line tool share. On 2026-12-05 the first signed build showed that this does not work for the tool. The app, sandboxed and signed with the Developer ID and the App Group 6X9SR4MVJ7.at.73c.chaoz, opens the store in the group container. The tool in the app bundle, signed with the same team and the same App Group, but not sandboxed, cannot open the file: macOS refuses it. The result is the same when VS Code starts the tool and when launchd starts it.
A sandboxed tool is not a good solution: it cannot read or write files in the folders of the user, so export and input from files do not work.
On 2026-12-05 the owner chose this decision from three options. The other options were an app with no sandbox, and a tool that sends its commands to the app over XPC.

## Decision
This decision replaces ADR-007. Only the store location and the signature of the tool change. The other parts of ADR-007 stay:
- The macOS app requires macOS 27 or later.
- GitHub Actions builds the app, signs it with the Developer ID of the owner, and sends it to Apple for notarization.
- The app runs in the App Sandbox from the first build, also with the Developer ID.
- The global shortcut uses an API that works in the sandbox and needs no Accessibility permission.
- For the AI, the agent tool starts the command-line tool of chaoz as its tool server. The app does not start the agent tool.
New:
- The store is ~/Library/Application Support/chaoz/chaoz.db, in the real home folder of the user, not in the container of the app.
- The app reaches this folder with the entitlement com.apple.security.temporary-exception.files.home-relative-path.read-write for /Library/Application Support/chaoz/.
- The app and the tool have no App Group. The tool is in the app bundle, signed with the same team and the hardened runtime, with no sandbox and no entitlements.

## Consequences
The app and the tool use the same rule for the store and need no probe of a container.
The Mac App Store does not accept a temporary exception. A release in the App Store needs an App Group container again, and a different way for the tool to reach the store, for example XPC to the app. ADR-007 said that a release in the App Store needs no change of the store location: this is no longer true.
ADR-015, the form of the App Group identifier, has no use now. It is superseded by this decision.
A store in the group container from a test build before this decision is not moved.
