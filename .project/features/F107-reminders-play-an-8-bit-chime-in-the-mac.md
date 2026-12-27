---
id: F107
title: Reminders play an 8-bit chime in the Mac app and the web client
status: done
phase: P03
tags: [app, web]
decisions: [ADR-047]
files: [web/app/src/lib/chime.js, web/app/src/lib/reminders.js, web/app/src/SettingsDialog.svelte, web/app/test/reminders.test.mjs, scripts/chime-wav.mjs, scripts/build-app.sh, app/Chaoz/Resources/Reminder.wav, app/ChaozShared/Sources/ChaozShared/Reminders.swift, app/Chaoz/Tests/ChaozAppTests/ReminderTests.swift]
---

## Goal
A reminder is easy to hear: it plays a short 8-bit chime.

## Requirements
- One chime, square waves with a 25 % duty cycle, under one second, from web/app/src/lib/chime.js; scripts/chime-wav.mjs writes the same samples to app/Chaoz/Resources/Reminder.wav.
- Mac app: the notification plays Reminder.wav from the bundle (build-app.sh copies it); macOS System Settings turns the sound off.
- Web client: the page plays the chime with Web Audio when reminders are due, and the notification is then silent. Settings › Reminders: Play a chime (on by default) and Play.

## Acceptance
The web client plays the 8-bit chime when a reminder is due, with a switch and a Play button in Settings › Reminders; the Mac app notification plays Reminder.wav from the bundle. reminders.test.mjs checks that the chime is short and that Reminder.wav equals the samples of chime.js; ReminderSoundTests checks the file.
