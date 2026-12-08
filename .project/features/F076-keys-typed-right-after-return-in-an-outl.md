---
id: F076
title: Keys typed right after Return in an outline go into the new item, also before its editor is there
status: done
phase: P02
tags: []
decisions: []
files: [web/app/src/OutlineView.svelte, web/app/test/e2e.mjs]
---

## Goal
On a slow machine, the letters typed right after Return reached the command mode before the editor of the new item was there: o added another item and the first letters were lost. The CI run of app 0.1.6 failed on this in WebOutlineTests. The outline keeps these keys for at most a second and gives them to the editor when it is there.

## Requirements

## Acceptance
Letters, Backspace and Escape typed after a command that starts an edit and before the editor of the row is there go into that editor, in order; the wait ends after one second. The e2e step dispatches Return, o, i, l, Escape in one task and gets the item oil: it fails without the change and passes with it in Chrome, Firefox and WebKit. WebOutlineTests pass.
