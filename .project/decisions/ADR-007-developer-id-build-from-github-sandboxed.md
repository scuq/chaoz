---
id: ADR-007
title: Developer ID build from GitHub, sandboxed from the start for a later App Store release
status: superseded
date: 2026-12-04
tags: [app, macos, distribution]
superseded_by: ADR-016
files: [docs/principles.md]
---

## Context
On 2026-12-04 the owner decided: the app is for the owner's own Mac, built on GitHub and signed with the owner's Developer ID. A later release in the App Store must be possible without much work. The minimum version is macOS 27.
The App Store requires the App Sandbox. A sandbox added late changes the store location, the access of the command-line tool to the store, and how the app starts other programs.
The fixed decision "AI on the client" says that an adapter starts a local agent tool. A process that a sandboxed app starts is also in the sandbox, so an agent tool cannot work normally from it.

## Decision
The macOS app requires macOS 27 or later.
GitHub Actions builds the app, signs it with the Developer ID of the owner, and sends it to Apple for notarization.
The app runs in the App Sandbox from the first build, also with the Developer ID.
The store is in an App Group container that the app and the command-line tool share. The command-line tool is in the app bundle, signed with the same team and the same App Group.
The global shortcut uses an API that works in the sandbox and needs no Accessibility permission.
For the AI, the agent tool starts the command-line tool of chaoz as its tool server. The app does not start the agent tool.

## Consequences
A release in the App Store needs a new signing profile and the review, but no change of the store location or of the architecture.
The command-line tool must be installed from the app bundle, for example with a link in the PATH.
The AI adapter of principle 9 is the command-line tool as a tool server, for example through MCP. This changes the wording "an adapter starts a local agent tool" in docs/principles.md when the AI phase starts.
The build needs the Developer ID certificate and the notarization credentials as secrets in GitHub.
