---
id: F114
title: iOS: quick capture through a share extension, a widget, a Control Center control, and the Action button
status: planned
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozMobile/]
---

## Goal
A user captures a thought or a link on the phone in one or two taps (principle 2).

## Requirements
- A share extension takes text, URLs, and images and writes them to the inbox of the shared store.
- An App Intent New note backs a widget, a Control Center control, and the Action button. It opens the app with a new note and the keyboard up.
- The share extension and the app write to the store at the same time with no error.

## Acceptance
