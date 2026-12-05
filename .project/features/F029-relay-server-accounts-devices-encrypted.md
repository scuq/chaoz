---
id: F029
title: Server base: HTTP/1.1, HTTP/2, and HTTP/3 on port 8443 behind a reverse proxy, and the encrypted store
status: done
phase: P03
tags: [server]
decisions: [ADR-026, ADR-027]
files: [server/, Cargo.toml, Cargo.lock, .dockerignore, docs/server.md, README.md]
---

## Goal
The binary chaoz-server runs behind a reverse proxy, encrypts the traffic from the proxy with a certificate that it makes itself, and keeps its data encrypted on the disk (ADR-027).

## Requirements
- Crate server/: one static binary, configuration by file and environment, a container image, and a deploy guide with a tested Traefik configuration.
- TCP 8443 with HTTP/1.1 and HTTP/2, UDP 8443 with HTTP/3, TLS 1.2 as the minimum, on all listeners.
- At the first start the server makes a self-signed certificate for 10 years, writes it to a file, and prints its fingerprint. A command makes a new one. A certificate from files replaces it.
- Configuration of the public address and of the trusted proxy addresses. The server reads the Forwarded and X-Forwarded-For headers only from a trusted proxy.
- The SQLCipher database and sealed attachment files. The master key comes from outside the data directory. A command rotates the key, and a command writes a consistent backup.
- Limits of size and rate, an audit log with no note content, a health endpoint.
- Tests: a client that trusts the certificate gets the same answer over each of the three HTTP versions. A forwarded header from an address that is not trusted has no effect. Through Traefik in a container, a request, a WebSocket, and a long answer pass, and the proxy pins the certificate. A dump of the data directory shows no text of the test notes.

## Acceptance
The crate server/ builds chaoz-server: TLS listeners for HTTP/1.1 and HTTP/2 on TCP and HTTP/3 on UDP with one port number, a self-signed certificate for 10 years with its fingerprint, the public address and trusted proxies in the configuration, a SQLCipher database, sealed attachment files and a sealed certificate key, key rotation, backup, a rate limit, an audit log, and a health route. 12 tests pass: the same answer over the three HTTP versions, forwarded headers only from a trusted proxy, the live channel as WebSocket and as server-sent events, the rate limit, and a data directory with no text. The test with Traefik 3.6 in a container passes on request (it needs Docker): a request, a WebSocket and a long answer pass, and Traefik refuses a different certificate. The static image is 21.5 MB, and the deploy steps of docs/server.md ran against it with Traefik, also key rotate and backup. The ACME lines and HTTP/3 at the public side of the proxy are not tested.
