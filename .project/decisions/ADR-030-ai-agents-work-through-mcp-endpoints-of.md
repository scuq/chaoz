---
id: ADR-030
title: AI agents work through MCP endpoints of the server, and through a local interface of the client
status: accepted
date: 2026-12-05
tags: [ai, server, cli]
superseded_by:
files: []
---

## Context
ADR-011 said that the AI runs on the client only and that the server takes no part. On 2026-12-05 the owner asked that Claude and ChatGPT use the server over the internet: each user starts an MCP endpoint on a path, for their own notes or for notes that are shared with them. A note asks for help, and an agent picks the request up later, also when no device is online. With many users and many agents the server is a shared memory for projects. The owner also said: if an agent supports only local connections, the client on that system offers a local interface. ChatGPT connects only to remote MCP servers, as far as known on 2026-12-05. Claude Desktop and Claude Code also start local servers.

## Decision
- The AI still runs at the provider with the subscription of the user. The server runs no model and stores no provider key. The one interface for all providers is the Model Context Protocol (MCP).
- A user makes MCP endpoints in the app. An endpoint has a path with a random id on the server, a name, a scope, and rights. Scopes: all notes of the user, the notes with one tag, or selected notes, each with or without the notes that are shared with the user. Rights: read, write, and create notes. An endpoint has an end date or none, and the user turns it off at once.
- A new endpoint reads only the notes of the user and writes nothing, until the user gives more.
- An agent signs in with OAuth (ADR-028) and gets a token for one endpoint. For an agent that cannot do OAuth, an endpoint can have one long random token.
- The tools are the commands of the user, written once in the core: search, list and read notes with their outline and attachments, get an image, create a note, change text, add, move, check, and delete items, list and answer help requests, and list versions.
- Each call of an agent that changes a note is one change set with a version before and after it (ADR-029). The history names the endpoint as the author. The user restores the version before it.
- A help request is shared data of a note: the request text, who asked, the state (open, taken, done, canceled), and the answer. Note > Ask AI sets it. The tools list open requests in the scope of the endpoint, take one, and finish it.
- The server never calls an agent. The agent asks for open requests when the user tells it to, or on a schedule at the provider.
- The client offers the same tools locally for agents that support only local connections: `chaoz mcp` over stdio, and on request over HTTP on a loopback address. This works with no server and no account.

## Consequences
An agent works while all devices are off, and its changes sync to the devices later. The provider reads each note that its agent reads: the scope of an endpoint is the control of the user. Text of a shared note can hold instructions that mislead an agent, so the default scope has no shared notes and no write right, and the audit log shows each call. Images must be attachments that sync to the server before an agent can read them, so attachments come before the endpoints. Principle 9 and the fixed decision on AI change, and the non-goal 'AI that runs on the server' becomes 'a model that runs on the server'. ADR-011 is superseded. The rule of ADR-016 that the agent tool starts the command-line tool as its tool server stays for the local interface.
