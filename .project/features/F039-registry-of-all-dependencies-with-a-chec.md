---
id: F039
title: Registry of all dependencies, with a check for newer and vulnerable versions
status: done
phase: P03
tags: [build, security]
decisions: []
files: [scripts/deps.py, docs/dependencies.md, server/Containerfile, .github/workflows/server.yml, server/tests/traefik.rs, docs/server.md, README.md]
---

## Goal
One generated file lists each container image, system package, Rust crate, vendored C library, font, GitHub Action, and toolchain of chaoz, with its version and the parts that use it: server, client, test, or build. A check command reports newer versions and known vulnerabilities. The Dockerfile of the server is a Containerfile with pinned base images.

## Requirements

## Acceptance
server/Containerfile replaces server/Dockerfile, with the pinned build image rust:1.100.1-alpine3.24, and the build and the start of the image work on an arm64 Mac. scripts/deps.py writes docs/dependencies.md with 2 images, 4 Alpine packages, 3 vendored C libraries, the toolchains, 7 actions, 2 runners, 2 font families, and 530 crates, each with its version and its use by server, client, test, or other platforms, from cargo tree for each part. scripts/deps.py check reports known vulnerabilities from OSV, newer crates, image tags, and action releases, and exits 1 on a vulnerability.
