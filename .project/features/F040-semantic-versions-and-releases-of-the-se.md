---
id: F040
title: Semantic versions and releases of the server, the client core, and the app
status: done
phase: P03
tags: [build, server, app]
decisions: [ADR-032]
files: [scripts/version.py, app/Chaoz/VERSION, scripts/build-app.sh, .github/workflows/server.yml, .github/workflows/app.yml, ffi/src/lib.rs, mcp/src/lib.rs, server/src/mcp.rs, server/tests/mcp.rs, cli/tests/mcp.rs, app/Chaoz/Sources/ChaozApp/AppDelegate.swift, app/Chaoz/Sources/ChaozApp/MainMenu.swift, README.md, docs/server.md]
---

## Goal
Each of the server, the client core, and the app has its own semantic version (ADR-032). The build on main releases a version whose tag does not exist: the git tag and, for the server, the image tags X.Y.Z and X.Y. The next build of the server releases 0.1.0.

## Requirements

## Acceptance
scripts/version.py shows server 0.1.0, core 0.1.0, and app 0.1.0, checks that core, ffi, sync, mcp, and cli have one version, and bump increments a part and updates Cargo.lock. release prints the version when origin has no tag PART-vX.Y.Z. The server workflow releases the server version with the image tags X.Y.Z and X.Y and the git tag, and the app workflow makes the tags of the core and the app after a successful build on main. The About window shows the build and the core version, and the MCP server info gives the version of the server on the server and of the core in chaoz mcp, which the tests check.
