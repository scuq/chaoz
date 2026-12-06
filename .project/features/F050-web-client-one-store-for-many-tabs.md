---
id: F050
title: Web client: one store for many tabs
status: planned
phase: P04
tags: [web, store, core]
decisions: [ADR-034]
files: [web/app/]
---

## Goal
Several tabs and the installed app of one browser use the same store with no error. The file pool on OPFS has one connection (F046), so one worker owns the store and the other tabs use it.

## Requirements
- The first tab takes a Web Lock and starts the worker with the store. Each other tab gets a message port to that worker and sends its calls there.
- When the tab with the store closes or hides, the worker closes the store and the lock passes to the next tab, which opens the store. No call is lost: a call that waits runs after the change. This also solves the page that Safari keeps alive (F046).
- A change in one tab shows in each other tab.
- Tests in Chrome, Firefox, and Safari: open three tabs, close the tab with the store while another tab types, and compare the store.
- Measure the time of a call through the port and the time of the change of the owner, and hold them against the budgets of principle 1.

## Acceptance
