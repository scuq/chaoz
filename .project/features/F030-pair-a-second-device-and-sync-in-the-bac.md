---
id: F030
title: Accounts, sign-in, and OAuth for devices and agents
status: done
phase: P03
tags: [server, security]
decisions: [ADR-028]
files: [server/src/accounts.rs, server/src/oauth.rs, server/src/totp.rs, server/src/web.rs, server/src/app.rs, server/src/config.rs, server/src/main.rs, server/src/store.rs, server/assets/, server/tests/accounts.rs, docs/server.md]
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
Met on 2026-12-06. Registration is open, invite, or closed, and invite is the default. The first account is the administrator. The server tool makes invites, lists, locks, opens, and resets accounts while the server runs. A user signs in with a passkey (webauthn-rs, discoverable, no name), or with a password (Argon2id) and a TOTP code. The server makes no account before the first right TOTP code. Each account gets 10 recovery codes. The server is an OAuth 2.1 authorization server: code flow with PKCE S256, metadata of RFC 8414 and RFC 9728, client registration of RFC 7591, access tokens of 10 minutes, refresh tokens that rotate, revocation of RFC 7009. The store keeps only hashes of codes and tokens. The page /account lists the connections with Revoke. Wrong tries give a delay that grows to 15 minutes for each name and each address, and a wrong password, an unknown name, and a locked account give the same answer. Tests: 14 unit tests and 9 flow tests with a scripted client in server/tests/accounts.rs. They cover each registration setting, both sign-in ways with an authenticator in software, the code flow, a reused refresh token that revokes the grant, a locked account that gets no token, and 20 wrong passwords that make the right password wait. Not tested: the passkey pages in a real browser, the OAuth flow against the Claude and ChatGPT connectors (planned for F035), and the container image with the new dependencies. The only scope is account. The scopes of agents come with F035.
