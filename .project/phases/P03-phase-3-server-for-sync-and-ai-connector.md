---
id: P03
title: Phase 3: server for sync, sharing, and AI agents
status: in_progress
---

## Goal
A server for many users on the public internet (ADR-026, ADR-027, ADR-028). It syncs the notes of each user between their devices, lets users share notes read-only or read-write with versions (ADR-029), and gives AI agents such as Claude and ChatGPT MCP endpoints on the notes (ADR-030). A note asks the AI for help, an agent does the work while the devices are off, and the result syncs back. The server is a shared memory for several users and several agents.

## Exit criteria
The owner runs the server behind a reverse proxy on a public host. The proxy has the public certificate and trusts the certificate of the server. A second person registers with an invite.
Two Macs of one user edit the same notes offline and online and get the same state. A copy of the data directory of the server shows no text.
The owner shares a note read-write with the second person. Both edit it, the history names both, and a restore works.
The owner pastes a screenshot into a note and selects Ask AI. ChatGPT and Claude each find the request through an endpoint, read the image, write the note, and finish the request. The result shows on the Mac, and a restore brings the old note back.
Claude Code uses the same tools through the local interface with the network off.
