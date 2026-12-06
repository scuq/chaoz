---
id: ADR-033
title: A separate admin account with a one-time password, forced TOTP, and admin pages on /admin with their own protections
status: accepted
date: 2026-12-06
tags: [server, security]
superseded_by:
files: []
---

## Context
ADR-028 made the first registered account the administrator, and the administrator worked only with the command-line tool of the server. The owner asked for an admin account that is set up at the first start, with a password that the server prints one time, a forced change of the password and forced TOTP at the first sign-in, and pages on /admin. The pages show the signed-in users and the storage of each user, turn accounts off and on, and open the server for registration. /admin must have a rate limit and a temporary lockout of addresses after wrong sign-ins (2026-12-06).

## Decision
- This decision replaces two lines of ADR-028: the first account is no longer the administrator, and the administrator also works through the pages on /admin. Each other line of ADR-028 holds.
- The administrator is one account with the name admin, which no user can register. At the first start the server makes it with a random password and prints the password one time to stdout.
- At the first sign-in the administrator must set a new password and add a TOTP secret. After that each sign-in needs the password and a TOTP code. The account has no passkey and no recovery codes. chaoz-server admin reset prints a new one-time password and removes the TOTP secret.
- The admin account signs in only on /admin/login. It gets no session for /account, no OAuth grant, and no notes. A user session never opens /admin.
- The admin session has its own cookie with SameSite=Strict and ends after 30 minutes. Each form has the CSRF token of the session and must come from the origin of the server.
- /admin has its own rate limit for each address. After a number of wrong sign-ins from one address in 15 minutes, the address cannot open /admin for a time. The account also gets the growing delay of ADR-028. The option admin_allow limits /admin to a list of networks.
- The pages show each user with the state, the browser sessions, the device and agent connections, the last activity, and the bytes of the store and the attachments. The administrator turns an account off and on, sets the registration to open, invite, or closed, and makes invite links.
- The registration that the administrator sets is in the database and wins over the configuration. The audit log keeps each admin action.

## Consequences
The one-time password is in the log of the container until the first sign-in changes it, so the operator signs in soon after the first start. A lost TOTP secret of the admin needs a shell on the server: chaoz-server admin reset. The first user of a new server is an ordinary account. The server keeps no plain password: the one-time password is only in the output.
