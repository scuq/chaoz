---
id: F007
title: Spike: hide the Markdown characters with correct cursor movement
status: done
phase: P01
tags: [app, editor, spike]
decisions: [ADR-006]
files: [app/ChaozEditor/, app/Chaoz/, .project/config]
---

## Goal
Find out if TextKit 2 can hide the Markdown characters (principle 6) and keep the cursor movement and selection correct.

## Requirements
- Hide the marks of bold, italic, code, links, and headings outside the line of the cursor.
- Show them again on the line of the cursor.
- Measure the typing and open times with the option on.

## Acceptance
- ADR-014 records the method: hidden marks stay in the text with a font of 0.01 points and no color, outside the lines of the selection; the line of the cursor shows them.
- HideMarkdownSpikeTests on the reference Mac in release, option off and on: open at the start 6.4 and 7.2 ms median, in the middle 8.6 and 10.0 ms, Down to the next line 3.8 ms p99, a key in a normal line 2.2 ms p99, a key in a paragraph of 2,000 words 15.2 ms p99. The text and the changes stay the same.
- Up and Down keep the x of the cursor: 0.5 points to the side, against 73 points before the correction.
- The option is ReadingSettings.hidesMarkdown, off by default; the first app build has it in View > Hide Markdown Characters (Shift-Command-H).
