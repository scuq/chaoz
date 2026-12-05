---
id: ADR-027
title: The server is one Rust binary: HTTP/1.1, HTTP/2 and HTTP/3 on port 8443 with ACME, and an encrypted SQLite store
status: proposed
date: 2026-12-05
tags: [server]
superseded_by:
files: []
---

## Context
The server of ADR-026 is on the public internet. The owner set these requirements on 2026-12-05: HTTP/1.1, HTTP/2, and HTTP/3 on port 8443, and ACME support in the server for its certificate. The principles say that the server is built from the same core as the clients. A fact that limits the design: an ACME certificate authority validates only through port 80 (HTTP-01), through port 443 (TLS-ALPN-01), or through DNS (DNS-01). It never connects to port 8443.

## Decision
- A crate server/ in the workspace builds one static binary, chaoz-server, in Rust with tokio. It runs as one container.
- One port number: TCP 8443 for HTTP/1.1 and HTTP/2 (selected by ALPN), and UDP 8443 for HTTP/3 over QUIC. An Alt-Svc header announces HTTP/3. TLS 1.3, with TLS 1.2 as the minimum. Proposed crates: hyper and axum, quinn and h3, rustls.
- ACME (RFC 8555) is in the binary, with Let's Encrypt as the default authority. The server gets the certificate, renews it at two thirds of its lifetime, and loads it with no restart. Two challenge types: TLS-ALPN-01 on the same listener, which works when public TCP port 443 forwards to 8443, and DNS-01 through RFC 2136 or a hook command, which works with port 8443 only. A certificate from files stays possible.
- Store: one SQLite database with whole-database encryption (SQLCipher through rusqlite), with the FTS5 index in it. Attachments are files, each sealed with XChaCha20-Poly1305 and its own key, which the database holds.
- The master key is 32 bytes from a file, an environment variable, or a system credential, outside the data directory. A command rotates it.
- The server uses the core for merge, search, and the agent tools.
- A live channel tells online clients about new changes: WebSocket, with server-sent events as the fallback.
- Limits of size and rate for each account and each address, an audit log with no note content, a health endpoint, and a command-line tool for the administrator.
- The server has web pages only for sign-in, consent, registration, and account security. Notes have no web app.

## Consequences
One binary and one port number make the deployment small. The firewall must open TCP and UDP 8443. With no forward of port 443 and no DNS access, ACME cannot give a certificate: the deploy guide must say this first. SQLite limits the server to one machine. That is enough for a small group, and the store sits behind an interface so that a different database can replace it. The search index is inside the encrypted database, so no plain index is on the disk. HTTP/3 in Rust is younger than HTTP/2: the server must work when UDP is blocked. Test early if ChatGPT and Claude connectors accept a URL with port 8443.
