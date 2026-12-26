---
id: F111
title: iOS: the logic that both apps use moves to the package ChaozShared
status: planned
phase: P05
tags: [app, ios]
decisions: [ADR-048]
files: [app/ChaozShared/, app/Chaoz/]
---

## Goal
Both apps use one copy of the logic that needs no AppKit or UIKit.

## Requirements
- A new package app/ChaozShared holds PaletteModel, Endpoints, History, the sync scheduler from Sync.swift without NSWorkspace, and StoreWatcher where it does not need AppKit.
- The Mac app imports ChaozShared, and its tests pass with no change in behavior.
- ChaozShared builds for macOS and iOS, and its tests run on both.

## Acceptance
