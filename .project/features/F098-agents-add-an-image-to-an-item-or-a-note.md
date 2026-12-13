---
id: F098
title: Agents add an image to an item or a note through MCP, from an address or from bytes, as a card cover
status: done
phase: P03
tags: [mcp, server, security]
decisions: []
files: [mcp/src/lib.rs, mcp/src/local.rs, mcp/src/guide.md, mcp/tests/tools.rs, server/src/fetch.rs, server/src/mcp.rs, server/src/attach.rs, server/src/lib.rs, server/Cargo.toml, server/tests/mcp.rs, cli/tests/mcp.rs, docs/server.md, README.md]
---

## Goal
An AI agent adds an image to an item or a note through MCP, so that it can give a card in Cards or Watch Tracker its poster. The guide tells agents the layout these views read.

## Requirements
- A tool add_image for connections that can write: note, optional item, url or data (Base64, also a data: address), optional name and cover.
- With an item the image is its cover (the line ![Cover](att:HASH), as the web client writes it); a second cover replaces the first. On the note, or with cover false, a line ![name](att:HASH) at the end.
- Only PNG, JPEG, GIF or WebP, at most 10 MB, by the bytes, not by the address. No SVG.
- The server downloads a url only over https on port 443, to public addresses only, pinned to the checked address, at most 3 redirects with the same checks, 10 MB and 10 s. chaoz mcp on the Mac takes data only.
- The scope and the rights of the endpoint apply; the attachment counts against the storage of the owner.
- The guide documents covers, Cards and the Watch Tracker layout.

## Acceptance
- An agent with write rights calls add_image with data on an item: the item text gets ![Cover](att:HASH); a second call replaces that line and keeps the other lines (mcp/tests/tools.rs).
- On the note, the image is a line at the end, and get_image gives it back.
- Not an image (SVG text), no source, both sources, bad Base64, and a url on chaoz mcp are refused; a read-only connection has no add_image.
- Over the server endpoint, the cover from data downloads for the owner through /v1/sync/attachments; https://127.0.0.1, 169.254.169.254, localhost and http:// addresses are refused; a note out of the scope takes no image; a read-only endpoint has no add_image (server/tests/mcp.rs).
- fetch.rs refuses each loopback, private, link-local, CGNAT, reserved, documentation and IPv6-embedded IPv4 address, other ports and user names; a real public https download works (ignored test, run by hand).
- The guide documents covers, Cards and the Watch Tracker layout.
