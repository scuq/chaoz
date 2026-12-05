---
id: F029
title: Server base: HTTP/1.1, HTTP/2, and HTTP/3 on port 8443 behind a reverse proxy, and the encrypted store
status: planned
phase: P03
tags: [server]
decisions: [ADR-026, ADR-027]
files: []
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
