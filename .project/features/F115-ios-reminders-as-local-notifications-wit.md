---
id: F115
title: iOS: reminders as local notifications with the chime
status: planned
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozMobile/]
---

## Goal
A task with a date reminds the user on the phone.

## Requirements
- The app schedules a local notification with UNUserNotificationCenter for each open task with a date and time, and schedules them again after each sync and each edit.
- The sound is the chime Reminder.wav (F107).
- A tap on the notification opens the note at the task.
- iOS allows 64 pending notifications: the app schedules the next 64.

## Acceptance
