---
id: F029
title: Server base: HTTP/1.1, HTTP/2, and HTTP/3 on port 8443, ACME, and the encrypted store
status: planned
phase: P03
tags: [server]
decisions: [ADR-026, ADR-027]
files: []
---

## Goal
The binary chaoz-server answers on the public internet with a certificate that it gets itself, and keeps its data encrypted on the disk (ADR-027).

## Requirements
- Crate server/: one static binary, configuration by file and environment, a container image, and a deploy guide that starts with the ports and the ACME challenge.
- TCP 8443 with HTTP/1.1 and HTTP/2, UDP 8443 with HTTP/3, the Alt-Svc header, TLS 1.2 as the minimum.
- ACME with TLS-ALPN-01 and DNS-01 (RFC 2136 or a hook command), renewal with no restart, and a certificate from files as the other option.
- The SQLCipher database and sealed attachment files. The master key comes from outside the data directory. A command rotates the key, and a command writes a consistent backup.
- Limits of size and rate, an audit log with no note content, a health endpoint.
- Tests: a client gets the same answer over each of the three HTTP versions. A test ACME server (Pebble) gives a certificate through each challenge type. A dump of the data directory shows no text of the test notes.

## Acceptance
