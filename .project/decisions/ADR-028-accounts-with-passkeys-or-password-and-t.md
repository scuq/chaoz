---
id: ADR-028
title: Accounts with passkeys or password and TOTP, and OAuth 2.1 for devices and agents
status: accepted
date: 2026-12-05
tags: [server, security]
superseded_by:
files: []
---

## Context
The server of ADR-026 is public, so each request must prove who sends it. The owner asked for secure authentication, and for registration that the operator can turn on and off (2026-12-05). Three kinds of clients sign in: the apps and the command-line tool of a user, and AI agents at a provider (ADR-030). The MCP authorization rules, as known on 2026-12-05, ask a remote MCP server for OAuth 2.1 with PKCE, metadata for discovery, and registration of clients at run time.

## Decision
- Registration has three settings: open, invite, and closed. The first account is the administrator. The administrator makes invites and locks accounts with the command-line tool of the server.
- A user signs in with a passkey (WebAuthn), or with a password and a time-based one-time password (TOTP). The password is stored as an Argon2id hash. A password with no second factor is not accepted. The user gets recovery codes at registration.
- The server is an OAuth 2.1 authorization server. Each client uses the authorization code flow with PKCE. The app and the command-line tool open the system browser and get the code on a loopback address. Agents register as clients at run time and use the metadata documents for discovery.
- Access tokens live for minutes. Refresh tokens rotate, and a reused refresh token revokes the grant. The server stores only hashes of tokens.
- Each grant is one device or one agent connection. The user sees the list and revokes one entry. A device token has the scope of the account. An agent token has only the scope of one MCP endpoint (ADR-030).
- Sign-in has a rate limit for each account and each address, with a growing delay. The answers do not show if an account exists.
- The audit log of each user shows sign-ins, grants, shares, and agent calls.

## Consequences
No shared secret is in a configuration file of a client. One login page serves the app, the command-line tool, and each agent. The server needs no mail server: recovery is by recovery code or by the administrator. A lost second factor and lost recovery codes need the administrator. Passkeys need a browser for the sign-in, which the loopback flow gives. The exact OAuth documents for ChatGPT and Claude connectors need a test against both before F035 is done.
