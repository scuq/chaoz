---
id: F041
title: Admin account and admin pages on /admin
status: done
phase: P03
tags: [server, security]
decisions: [ADR-033, ADR-028]
files: [server/src/admin.rs, server/src/accounts.rs, server/src/app.rs, server/src/config.rs, server/src/lib.rs, server/src/main.rs, server/src/serve.rs, server/src/store.rs, server/src/web.rs, server/assets/app.css, server/tests/admin.rs, server/tests/accounts.rs, docs/server.md, README.md]
---

## Goal
The server sets up the admin account at the first start and prints its one-time password. The first sign-in on /admin forces a new password and TOTP. The pages show the users with sessions, last activity, and storage, turn accounts off and on, set the registration, and make invites. /admin has a rate limit, a temporary lockout of addresses after wrong sign-ins, and an optional list of permitted networks.

## Requirements

## Acceptance
The first start makes the account admin with a one-time password of 120 bits that only stdout shows. The first sign-in on /admin/login with it leads to a setup that needs a new password of 12 to 200 characters, not the one-time password, and a TOTP code. After that each sign-in needs the password and TOTP. The admin account cannot sign in on /login, its cookie is no user session, and the user commands of the server tool do not reach it. chaoz-server admin reset prints a new one-time password. /admin shows each user with on or off, signed in, sessions, connections, last connection, and the bytes of the store and attachments. It turns accounts off and on, sets the registration (stored, wins over the configuration), and makes invite links, each with a CSRF token, an origin check, and an audit entry. The admin cookie has SameSite=Strict and 30 minutes. /admin has its own rate limit, a lockout of an address after 5 wrong sign-ins in 15 minutes for one hour, and admin_allow. Tests: 4 flow tests in server/tests/admin.rs and 3 unit tests. Not tested: the pages in a real browser.
