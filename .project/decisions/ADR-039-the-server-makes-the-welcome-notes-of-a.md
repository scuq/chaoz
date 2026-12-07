---
id: ADR-039
title: The server makes the welcome notes of a new account
status: accepted
date: 2026-12-07
tags: [server, welcome]
superseded_by:
files: []
---

## Context
A new user starts with an empty list and does not find the outline mode or the AI endpoints. Welcome notes that each new device makes would go to the account at the first sync and give one copy for each device: the sync pushes the local changes before it fetches.

## Decision
The server makes three notes in the store of an account when a sign-up makes that account: a text note, an outline, and how to connect ChatGPT or Claude. The texts are files in server/welcome/. A new way to sign in for an existing account, an account of the operator, and an account with no room get no notes. A failure does not stop the sign-up: the audit log gets welcome_failed. The notes have versions with the author chaoz.

## Consequences
This is the first content that the server writes by itself. Devices get the notes with the first sync, so the notes exist one time in each account. A user with no account gets no welcome notes. Existing accounts get none; an admin command can come later. A new text of the notes reaches new accounts only.
