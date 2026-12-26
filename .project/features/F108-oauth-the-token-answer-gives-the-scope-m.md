---
id: F108
title: OAuth: the token answer gives the scope mcp, and the audit log keeps each auth failure
status: done
phase: P03
tags: [server]
decisions: []
files: [server/src/oauth.rs, server/src/mcp.rs, server/src/admin.rs, server/tests/mcp.rs, server/tests/accounts.rs, docs/server.md]
---

## Goal
Claude connects to an MCP endpoint with OAuth, and the operator sees in the audit log why a sign-in of a client failed.

## Requirements
- The token answer gives the scope mcp for an endpoint grant: the scope that the client asked for. It was not the cause of the failed connect of Claude: Cloudflare blocked each request with the user agent Claude-User (its own 403 page, before Traefik). Claude does discovery, registration, and the token with a different user agent, so these worked. The fix for that is in Cloudflare, not in the server.
- The audit log keeps authorize_refused, token_refused (with the reason: missing parameter, expired code, PKCE, used code, and so on), and mcp_token_refused (a token that the endpoint refuses; not a request with no token). No token goes into the log.
- The admin page counts the new entries with the refused tokens.

## Acceptance
The token answer of an endpoint grant gives the scope mcp, and the token works at its endpoint (server/tests/mcp.rs). A refused authorization, token request, or MCP token puts authorize_refused, token_refused, or mcp_token_refused with the reason into the audit log (tests mcp.rs and accounts.rs).
