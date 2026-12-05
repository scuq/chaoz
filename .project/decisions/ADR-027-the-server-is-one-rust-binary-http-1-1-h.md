---
id: ADR-027
title: The server is one Rust binary behind a reverse proxy: HTTP/1.1, HTTP/2, and HTTP/3 on port 8443 with its own certificate, and an encrypted SQLite store
status: accepted
date: 2026-12-05
tags: [server]
superseded_by:
files: []
---

## Context
The server of ADR-026 is on the public internet. The owner set the requirements on 2026-12-05: HTTP/1.1, HTTP/2, and HTTP/3 on port 8443. The public address is on ports 80 and 443 of a reverse proxy, for example Traefik, and the proxy gets the public certificate through ACME. So the server needs no ACME. The traffic between the proxy and the server must still be encrypted, and HTTP/3 needs TLS, so the server makes a long-lived self-signed certificate. The principles say that the server is built from the same core as the clients.

## Decision
- A crate server/ in the workspace builds one static binary, chaoz-server, in Rust with tokio. It runs as one container.
- One port number: TCP 8443 for HTTP/1.1 and HTTP/2 (selected by ALPN), and UDP 8443 for HTTP/3 over QUIC. All listeners use TLS, with TLS 1.2 as the minimum. Proposed crates: hyper and axum, quinn and h3, rustls.
- The server has no ACME. At the first start it makes a key and a self-signed certificate with a lifetime of 10 years and the names from the configuration. It writes the certificate to a file and prints its fingerprint, so that the proxy can trust this one certificate. A command makes a new one. A certificate from files replaces it if the operator gives one.
- The server expects a reverse proxy. The configuration gives the public address, which the server uses in OAuth documents and in the addresses of MCP endpoints. It gives the addresses of the proxies that the server trusts. Only from these the server reads the Forwarded and X-Forwarded-For headers, for rate limits and the audit log.
- The live channel (WebSocket, with server-sent events as the fallback) and long MCP answers must pass the proxy: the deploy guide has a tested Traefik configuration.
- Store: one SQLite database with whole-database encryption (SQLCipher through rusqlite), with the FTS5 index in it. Attachments are files, each sealed with XChaCha20-Poly1305 and its own key, which the database holds.
- The master key is 32 bytes from a file, an environment variable, or a system credential, outside the data directory. A command rotates it.
- The server uses the core for merge, search, and the agent tools.
- Limits of size and rate for each account and each address, an audit log with no note content, a health endpoint, and a command-line tool for the administrator.
- The server has web pages only for sign-in, consent, registration, and account security. Notes have no web app.

## Consequences
The proxy owns the public certificate and ports 80 and 443, so agents and clients see a standard HTTPS address, and the question about port 8443 for connectors goes away. The server needs no access to DNS and no open port 80. The path from the proxy to the server is encrypted, and the proxy can pin the certificate of the server. A client gets HTTP/3 from the proxy. Traefik and most proxies speak HTTP/1.1 or HTTP/2 to the server behind them, so the HTTP/3 listener of the server serves direct connections, for example in a private network or with a forward of the UDP port. A server with no proxy shows a self-signed certificate, which clients refuse: that setup is for tests only. A wrong list of trusted proxies lets a client fake its address, so the default list is empty. SQLite limits the server to one machine, which is enough for a small group, and the store sits behind an interface so that a different database can replace it.
