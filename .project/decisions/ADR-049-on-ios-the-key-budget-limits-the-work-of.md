---
id: ADR-049
title: On iOS the key budget limits the work of a key, not the wait for the next frame
status: accepted
date: 2026-12-27
tags: [app, ios, editor, performance]
superseded_by:
files: [app/ChaozEditor/Tests/ChaozEditorTests/BenchmarkTests.swift]
---

## Context
Principle 1 gives a key 16 ms, one frame, to show on the screen. BenchmarkTests measures a key with the wait for the next frame of the page (flush awaits requestAnimationFrame). On 2026-12-27 on an iPhone 17 (iOS 27.2.1), WebKit gave the page frames at 60 Hz, so each sample started after a frame and ended at the next one: 16.67 ms median and 20.3 ms p99, however small the work. The work of the same key without the wait was 1.94 ms median and 4.18 ms p99. A measure that is one frame or more cannot pass a budget of 16 ms on a display with frames of 16.7 ms. The Mac gave 2.9 ms median and 6.3 ms p99 with the wait. On 2026-12-27 the owner decided to check the work of a key on iOS.

## Decision
- On iOS, the key benchmark limits the work of a key: the key and the layout of the editor, with no wait for the next frame. The p99 must be inside 16 ms on a device, so the key always makes the next frame. In the Simulator the rule of BenchmarkTests for the Simulator applies (the median, inside 4 times the budget).
- The measure with the wait for the frame stays in the output on iOS, so a late frame still shows.
- On macOS, the key benchmark keeps the wait for the frame.
- The budget of 16 ms and the other budgets of principle 1 do not change.

## Consequences
The key benchmark on iOS no longer finds a frame that comes late for a reason outside the work of the key, such as the compositor; the printed measure with the frame shows it. If WebKit gives the page frames at 120 Hz on iOS, the measure with the frame can be the limit again.
