---
id: F007
title: Spike: hide the Markdown characters with correct cursor movement
status: planned
phase: P01
tags: [app, editor, spike]
decisions: [ADR-006]
files: []
---

## Goal
Find out if TextKit 2 can hide the Markdown characters (principle 6) and keep the cursor movement and selection correct.

## Requirements
- Hide the marks of bold, italic, code, links, and headings outside the line of the cursor.
- Show them again on the line of the cursor.
- Measure the typing and open times with the option on.

## Acceptance
- A decision record: the method, or the reason that the option waits.
