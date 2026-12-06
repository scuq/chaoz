---
id: F043
title: Forms of the server pages work in a browser: the origin check
status: done
phase: P03
tags: [server, security, bug]
decisions: []
files: [server/src/web.rs, server/tests/admin.rs, server/tests/accounts.rs]
---

## Goal
With Referrer-Policy no-referrer a browser sends Origin: null with each form POST, also to the same site, so origin_ok refused each form of /login, /register, /account, and /admin on chaoz.abyle.org. The pages send Referrer-Policy same-origin, and the check also reads Sec-Fetch-Site. The tests send the headers of a browser.

## Requirements

## Acceptance
The pages send Referrer-Policy same-origin, so a browser sends the origin of the page with each form. origin_ok refuses a form with Sec-Fetch-Site other than same-origin or none, and an Origin that is not the origin of the server, also null. A test sends the headers of a browser: the admin sign-in and /login work with the origin and same-origin, and Origin null, cross-site, and same-site get 403. Seen on chaoz.abyle.org with server 0.1.0, where each form of the pages got 403.
