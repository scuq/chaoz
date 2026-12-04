---
id: ADR-015
title: The App Group ID has the macOS form with the Team ID first
status: superseded
date: 2026-12-05
tags: [app, macos, distribution]
superseded_by: ADR-016
files: [app/ChaozCore/Sources/ChaozCore/StoreLocation.swift, cli/src/main.rs]
---

## Context
ADR-007 puts the store in an App Group container that the app and the command-line tool share. The first ID was group.6X9SR4MVJ7.at.73c.chaoz, the form of iOS.
On 2026-12-04 the first build showed that macOS does not let a program use that container unless a registered provisioning profile allows the group: the command-line tool and the app with no signature got "Operation not permitted". A provisioning profile is part of a bundle, so the bare command-line binary cannot carry one.
macOS also accepts the form with the Team ID first. For that form, the signature with the team is enough, with no profile. The Mac App Store accepts both forms.

## Decision
On 2026-12-05 the owner decided: the App Group ID is 6X9SR4MVJ7.at.73c.chaoz.
The app and the command-line tool are signed with the Developer ID of team 6X9SR4MVJ7 and have this group in their entitlements. Neither needs a provisioning profile.

## Consequences
The store is ~/Library/Group Containers/6X9SR4MVJ7.at.73c.chaoz/chaoz.db.
A build with no signature still uses ~/Library/Application Support/chaoz/chaoz.db.
An iOS app cannot share this container. Sync, not a shared folder, connects the devices (ADR-009).
A store of a build with the old ID is not moved. Copy the file by hand if it has notes.
