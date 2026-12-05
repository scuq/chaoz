---
id: F033
title: Remote MCP endpoint for ChatGPT
status: planned
phase: P03
tags: [ai, server]
decisions: [ADR-025]
files: []
---

## Goal
ChatGPT (and Claude connectors) reach the tools of F031 over HTTPS, as ADR-025 decides.

## Requirements
- Only after the owner accepts an option of ADR-025.
- Option A: remote MCP over Streamable HTTP with OAuth 2.1 for the owner on the server; each call passes to an online device over the WebSocket of F029 and back; nothing on disk or in logs.
- AI access is off by default; the app turns it on, shows it in the status line, and lists each call in an AI log.
- A test with an MCP client over HTTPS: a call with AI access off fails; on, it reads a note from the device.

## Acceptance
