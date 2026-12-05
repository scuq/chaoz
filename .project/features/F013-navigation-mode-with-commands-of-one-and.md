---
id: F013
title: Navigation mode with commands of one and two letters
status: done
phase: P02
tags: [outliner]
decisions: [ADR-004, ADR-019, ADR-020]
files: [app/Chaoz/Sources/ChaozApp/Outliner/, app/Chaoz/Sources/ChaozApp/StatusLine.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Tests/ChaozAppTests/OutlineCommandTests.swift, README.md]
---

## Goal
Escape gives a navigation mode where letters are mnemonic commands in families, like Checkvist (principle 5, ADR-008).

## Requirements
- The command mode of ADR-020 takes the keys of vi (j k h l, g g, G, i, a, o, O) and families of two letters: d d trash, y y copy, m j/k/t/b move, z c/o/M/R/d fold and hide done, t t task, > > and < < indent and outdent, g o open as note, e e edit.
- The status line shows the first letter while the mode waits for the second; Escape drops it; a wait of 1.5 s starts again.

## Acceptance
In the command mode the vi keys and the two-letter families run the commands; the status line shows a pending first letter, and Escape drops it. lettersAreCommands passes; the full tests pass.
