---
id: F115
title: iOS: reminders as local notifications with the chime
status: done
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozMobile/, app/ChaozShared/Sources/ChaozShared/Reminders.swift, app/ChaozShared/Tests/ChaozSharedTests/ReminderTests.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, scripts/ios-project.py, README.md]
---

## Goal
A task with a date reminds the user on the phone.

## Requirements
- The app schedules a local notification with UNUserNotificationCenter for each open task with a date and time, and schedules them again after each sync and each edit.
- The sound is the chime Reminder.wav (F107).
- A tap on the notification opens the note at the task.
- iOS allows 64 pending notifications: the app schedules the next 64.

## Acceptance
The iOS app schedules a local notification with UNUserNotificationCenter for each open task with a date and time through Reminders of ChaozShared, and plans them again after each edit, each sync, and each write of the share extension (NotesModel.reload). The sound is Reminder.wav in the app bundle (scripts/ios-project.py). A tap opens the note at the task: the row of an outline, or the line of the task in a text note (ReminderOpenTests). The plan keeps at most 60 of the 64 pending notifications of iOS, as on the Mac (ReminderPlan.maxPending). The owner tested on the iPhone: the permission, the chime, a tap in a text note and in an outline, and a reminder that came by sync from the Mac.
