---
id: F127
title: The images of captures come to a device only on request
status: done
phase: P06
tags: []
decisions: [ADR-050]
files: [core/src/gamedata.rs, sync/src/proto.rs, sync/src/lib.rs, sync/tests/client.rs, web/app/core/src/sync.rs, web/app/src/worker.js, web/app/src/App.svelte, web/app/src/OutlineView.svelte, web/app/src/GameBuildView.svelte, ffi/src/lib.rs, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift]
---

## Goal
The images of the captures in an inbox note of nyx24 are large and temporary. The sync gives a device the text of each capture, but not its image. The image comes when the user clicks Sync Images in the inbox of Game Builds (web), or Note › Sync Images (Mac).

## Requirements

## Acceptance
The sync gives a device the text of each capture in a #nyx24/inbox note, but not its image; other notes get their images as before. The image comes when the user asks: Sync Images in the inbox of Game Builds (web, with the count of images on the server only), or Note › Sync Images on the Mac. Sync test the_images_of_the_nyx24_inbox_come_only_on_request passes, and the full test run passed with F126.
