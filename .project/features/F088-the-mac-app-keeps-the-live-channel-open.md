---
id: F088
title: The Mac app keeps the live channel open, so that a change of an agent shows at once
status: in_progress
phase: P03
tags: [app, sync, ffi]
decisions: []
files: [ffi/src/lib.rs]
---

## Goal
A change of an agent shows in the Mac app at once. Before, the app opened a new connection to the live channel after each change, and a change in that gap waited for the timer of five minutes. Now one listener thread in the FFI keeps the connection open, gives each change to wait_change, and asks for a sync after each new connection.

## Requirements

## Acceptance
