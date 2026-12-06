---
id: ADR-032
title: Semantic versions for the server, the client core, and the app, released by the build on main
status: accepted
date: 2026-12-06
tags: [build, server, app, core]
superseded_by:
files: []
---

## Context
All crates had the version 0.1.0 by default, the app got its version from a default in scripts/build-app.sh, and the image of the server had only the tags of the commit and main. An operator cannot pin a release of the server, and a user cannot report which build they run. The three parts change at different speeds: the server, the Rust core of the clients, and the macOS app.

## Decision
- Each of three parts has its own version in the form of SemVer 2.0.0: the server, the client core, and the client frontend.
- The server version is in server/Cargo.toml. Its interface is the HTTP API with the sync protocol, OAuth, and the MCP endpoints, the configuration keys, the data directory, and the commands of chaoz-server.
- The client core version is in core/Cargo.toml, and ffi, sync, mcp, and cli have the same version. Its interface is the store file, the interface for the apps (UniFFI), the commands of chaoz, and the tools of chaoz mcp.
- The client frontend version is in app/Chaoz/VERSION. Its interface is what the user sees: the windows, the keys, and the settings. The build number of the app stays the count of commits.
- Before 1.0.0, a change that breaks the interface increments the minor number, and each other change increments the patch number. From 1.0.0 the rules of SemVer apply as written.
- scripts/version.py shows, checks, and increments the versions. It also updates Cargo.lock.
- A version is released when a workflow on main succeeds and the git tag of the version does not exist: server-vX.Y.Z, core-vX.Y.Z, or app-vX.Y.Z. The workflow then makes the tag. A version tag of the image is never written twice.
- The image of the server gets the tags X.Y.Z and X.Y at its release, and the tags of the commit and main with each build.
- chaoz-bench is a tool of the tests and has no version of its own.

## Consequences
A change goes out as a release only after its version changed in the file. An operator pins the image tag X.Y.Z. The About window of the app shows the versions of the app and the core, and /v1/info and the MCP server info show the version of the server. The tags of the app and the core wait until the app workflow succeeds.
