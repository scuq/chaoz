---
id: F033
title: Share a note read-only or read-write
status: done
phase: P03
tags: [app, server, sync]
decisions: [ADR-029, ADR-031]
files: [core/src/peer.rs, core/src/notes.rs, core/src/lib.rs, server/src/share.rs, server/src/sync.rs, server/src/versions.rs, server/src/store.rs, server/src/app.rs, server/src/lib.rs, sync/src/lib.rs, sync/tests/client.rs, ffi/src/lib.rs, cli/tests/cli.rs, app/Chaoz/Sources/ChaozApp/Share.swift, app/Chaoz/Sources/ChaozApp/Sync.swift, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, app/Chaoz/Sources/ChaozApp/Sidebar.swift, app/Chaoz/Sources/ChaozApp/NoteList.swift, app/Chaoz/Tests/ChaozAppTests/ShareTests.swift, docs/server.md, README.md]
---

## Goal
The owner of a note shares it with other users of the server, read-only or read-write, and the server holds each user to the role (ADR-029).

## Requirements
- Note > Share: add a user by name with the role read or write, change the role, remove the user. A member can leave.
- The sidebar has a filter Shared. The note list and the note show the owner and the role.
- A read-only note cannot be edited in the app or through the command-line tool.
- The server refuses a change and a read with no right, also for an attachment and a version. The end of a share stops the sync of that note for the member at once.
- Pin and archive of a shared note are personal.
- Tests with three accounts: read, write, a refused write, a role change while a member is offline, and the end of a share.
- A shared note stays in the store of its owner (ADR-031). The server gives the batches and the searches of a member to that store. A move between notes of two owners goes as two batches.

## Acceptance
The server keeps a table shares (note, member, role read or write) in the central database; the note stays in the store of its owner (ADR-031). can_read and can_write check the owner and the role at each request; the batches, snapshots, attachments, and versions of a member go to the store of the owner; a note that the user cannot read answers 404. Only the owner moves a shared note (owner_only). The personal data of a member stays in the store of the member. Routes: GET /v1/shares/ID, PUT and DELETE /v1/shares/ID/members/NAME (the owner, or a member that leaves), GET /v1/sync/shared with the version of the store of the owner. The live channel tells the members of each change of the note and of the share; the audit log gets share, share_removed, share_left. The client gets each shared note with a version of the store of its owner, writes a share mark (owner, role), makes a note with the role read read-only, keeps a read-only copy after the end of a share, and drops its copy on leave. The core has the filter Shared. The app has Note > Share (add by name with Can Read or Can Edit, change a role, remove, leave), the sidebar filter Shared, the owner and the role in the note list and the status line, and no Move to Trash for a note of a different user. Tests: sync/tests/client.rs with alice, bob (write), and carol (read): read and write sync, the pin stays personal, a refused write of Carol goes back, a move of Bob to the trash is refused and goes back, a role change while Bob is offline takes his edit back and makes the note read-only, the end of the share leaves Carol a read-only copy and the server gives her no version and no attachment, Bob leaves and loses the copy. cli test: the tool does not change a read-only note. App tests for the texts and the filter. Not tested: the Share window in the GUI; a server search for members does not exist yet (F035).
