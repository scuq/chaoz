# Connect ChatGPT or Claude

An AI agent can read your notes, make notes and outlines, and do the help requests that you
ask with **Ask AI**. The agent connects to an **AI endpoint** of your account over MCP. Each
change of the agent is a version of the note, so you can restore the note.

## 1. Make an endpoint

Make an endpoint in the web client or in the Mac app.

1. Sign in: **Sign in** in the web client, or Settings › Account in the Mac app.
2. Open Settings: **Settings** below the sidebar of the web client (⌥, or Alt+,), or Settings ›
   AI Endpoints › **Manage AI Endpoints…** in the Mac app.
3. Type a name, for example `Claude`.
4. Select the notes: **All Notes**, **Notes with a Tag**, or **The Open Note**.
5. Select the rights: **Can change notes** and **Can create notes**. A new endpoint can only read.
6. Click **Make Endpoint**, then **Copy Address**.

The switch of an endpoint turns it off, and **Delete** removes it: each agent of it loses its
access at once. The account page of the server shows from where your devices and agents connect.

## 2. Give the address to the agent

The menus of Claude and ChatGPT change, and these connectors are not tested with chaoz yet. If a
step is different, use the instructions of the provider for a custom MCP connector or server.

- **Claude** (claude.ai and the Claude apps): add a custom connector with the address. Claude
  opens a page of this server: sign in and approve the endpoint.
- **ChatGPT**: add a connector (an MCP server) with the address. Sign in and approve in the same
  way.
- **Claude Code**: run this command, then sign in with `/mcp`:

  ```
  claude mcp add --transport http chaoz ADDRESS
  ```

- **An agent that cannot sign in**: click **New Token…** and give the token to the agent as a
  bearer token. The token shows only one time.

## 3. Ask the agent

- "Make an outline note from this screenshot."
- "Read my notes with #work and list the open tasks."
- "Do my open help requests in chaoz."

The agent reads the guide of chaoz first, so it knows how notes, outlines, tags, and tasks work.
**Show Log** in the endpoint window shows each call of the agent.

## On the Mac, with no server

The command-line tool gives the notes of the Mac app to an agent on the same Mac: run
`claude mcp add chaoz -- chaoz mcp` for Claude Code. The README of chaoz has the setting for
Claude Desktop.

#welcome
