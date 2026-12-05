---
id: F030
title: Accounts, sign-in, and OAuth for devices and agents
status: planned
phase: P03
tags: [server, security]
decisions: [ADR-028]
files: []
---

## Goal
A person registers when the operator permits it, signs in with two factors or a passkey, and gives devices and agents tokens that the person can revoke (ADR-028).

## Requirements
- Registration: open, invite, or closed. The first account is the administrator. The server tool makes invites, locks an account, and resets a second factor.
- Sign-in pages: passkey, or password (Argon2id) with TOTP. Recovery codes. No account with a password only.
- OAuth 2.1: authorization code with PKCE, discovery metadata, registration of clients at run time, short access tokens, rotating refresh tokens, token hashes only in the store.
- A page lists the devices and agent connections of the user, with Revoke.
- Rate limits with a growing delay for each account and each address. No answer shows if an account exists.
- Tests: each flow with a scripted client. A reused refresh token revokes the grant. A locked account gets no token. 20 wrong passwords slow the next try.

## Acceptance
