---
id: F044
title: Live tests against a deployed server with two test accounts
status: done
phase: P03
tags: [server, sync, test]
decisions: []
files: [sync/tests/live.rs, .gitignore]
---

## Goal
The sync, the attachments, the shares, the versions, the MCP endpoints, and the storage limits work on a deployed server behind its proxy, not only on the test server. A developer runs the same checks after each deploy.

## Requirements
- Ignored tests in sync/tests/live.rs, so that cargo test does not run them.
- The credentials of two test accounts are in .secrets/, encrypted with gpg. The passphrase is in the keychain item chaoz-test-credentials. .secrets/ is in .gitignore.
- Each sign-in uses a TOTP step of its own: the tests wait for the next step.
- The storage tests need a limit that the administrator sets, so they are two tests: full, then room.

## Acceptance
On chaoz.abyle.org with server 0.2.0: live_sync_attachments_shares_versions_and_mcp passed all eight steps (three device sign-ins, two devices of one user, the live channel through Traefik and Cloudflare in about 230 ms, 21 MB of attachments, read and write shares with a refused write, a version and a restore, an MCP endpoint with a long token, the sign-out). live_storage_full got the refusal limit_store with a 10 MiB limit and kept the note on the device, and live_storage_room sent it after the limit was cleared.
