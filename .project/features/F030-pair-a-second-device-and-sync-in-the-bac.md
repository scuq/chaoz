---
id: F030
title: Pair a second device and sync in the background
status: planned
phase: P03
tags: [app, sync]
decisions: [ADR-024]
files: []
---

## Goal
A second Mac joins the account and the notes sync in the background with no action of the user (principle 8).

## Requirements
- Settings › Sync: create an account on a server URL, show the recovery code once, show a pairing code; on the other device, enter the code.
- The app uploads after changes and downloads on a live message, in the background, inside the budgets of principle 1.
- The status line shows sync state only when it fails or waits long.
- Remove this device; join again with the recovery code.

## Acceptance
