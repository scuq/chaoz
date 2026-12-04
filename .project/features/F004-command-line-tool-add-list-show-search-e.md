---
id: F004
title: Command-line tool: add, list, show, search, export
status: done
phase: P01
tags: [cli]
decisions: [ADR-007]
files: [cli/, core/src/store.rs, ffi/src/lib.rs, Cargo.toml, README.md]
---

## Goal
A script can do each data operation of phase 1 that the app can do (principle 7).

## Requirements
- A Rust binary named chaoz in cli/ on the same core.
- Commands: add, list, show, search, and export to Markdown.
- Each command has output for people and output for programs (--json). Errors go to stderr with a failure exit code.
- The tool uses the same store file as the app, in the App Group container (ADR-007). --store PATH or CHAOZ_STORE selects a different file.
- Export: the text of the item, then each child as a Markdown list item, nested by depth; a task is a task list item.
- The core gives data_version, so that the app can see a change from the tool. A read of the tool does not change it.
- The app bundle, the signature, and how the app shows a change from the tool are in F009.

## Acceptance
- Tests run the binary on a store file: add (arguments, stdin, --in, --task), list (top level, children, --recent), show, search, and export (stdout and --dir) each give the expected output for people, and with --json each output parses as JSON with the expected fields.
- An incorrect or unknown id gives a message on stderr and a failure exit code.
- A store that is open while the tool runs (the app) sees no change after list and search, sees a new data_version after add, and reads the new item.
- With no --store, the tool creates and uses ~/Library/Group Containers/group.6X9SR4MVJ7.at.73c.chaoz/chaoz.db.
