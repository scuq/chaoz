<script>
  // Settings (F064), as the settings window of the app: the theme and the text, the account,
  // and the AI endpoints of the user on the server (ADR-030). Each change applies at once.
  import { onMount } from "svelte";
  import { formatBarShown, setFormatBarShown, onFormatBar } from "./lib/formatbar.js";
  import { readModeOn, setReadModeOn } from "./lib/readmode.js";
  import { THEMES, FONTS, LIMITS, DEFAULTS } from "./lib/settings.js";
  import { backupAll } from "./lib/export.js";
  import { allowed as remindersAllowed, allow as allowReminders, soundOn, setSoundOn } from "./lib/reminders.js";
  import { playChime } from "./lib/chime.js";
  import { scopeText, rightsText, endpointSpec, endpointForm, callLine, endOfDay } from "./lib/endpoints.js";

  /// `settings` and `onchange(next)`: the reading settings. `hide` and `onhide()`: the Markdown
  /// option. `sync`: the state of the sync. `openNote`: the id of the open note, or null.
  let { settings, onchange, hide, onhide, sync, openNote = null, call, onsignin, onsignout, onclose } = $props();
  let bar = $state(formatBarShown());
  onMount(() => onFormatBar((on) => (bar = on)));
  let dialog = $state(null);

  const set = (change) => onchange({ ...settings, ...change });
  // Reminders of tasks (F106): the browser asks the user once.
  let reminders = $state(remindersAllowed() ? "granted" : typeof Notification === "undefined" ? "denied" : Notification.permission);

  // ---------- AI endpoints ----------
  const SCOPES = [
    ["all", "All Notes"],
    ["tag", "Notes with a Tag"],
    ["notes", "The Open Note"],
  ];
  let server = $state("");
  let endpoints = $state(null);
  let message = $state("");
  let name = $state("");
  let scope = $state("all");
  let tag = $state("");
  let shared = $state(false);
  let write = $state(false);
  let create = $state(false);
  let endsOn = $state(false);
  const inMonth = () => new Date(Date.now() + 30 * 86_400_000).toISOString().slice(0, 10);
  let ends = $state(inMonth());
  let mark = $state("");
  // The endpoint that the form changes (F083), or null for a new endpoint.
  let editing = $state(null);
  let keptNotes = $state([]);
  // The token that shows once: { name, token }.
  let token = $state(null);
  // The log that shows: { id, name, lines }.
  let log = $state(null);
  // The endpoint that waits for the confirmation of its delete.
  let deleting = $state(null);

  async function load() {
    if (!sync.signedIn) return;
    try {
      endpoints = await call("endpoints");
    } catch (e) {
      message = `The server did not answer: ${e.message}`;
    }
  }

  /// A call to the server, then the list again. A refusal shows in the message line.
  async function act(f) {
    try {
      const r = await f();
      await load();
      return r;
    } catch (e) {
      message = `The server refused: ${e.message}`;
      return undefined;
    }
  }

  /// The form shows the endpoint, to change it.
  function edit(ep) {
    const f = endpointForm(ep);
    editing = ep;
    ({ name, scope, tag, keptNotes, shared, write, create, mark } = f);
    endsOn = f.ends !== null;
    ends = f.ends ?? inMonth();
  }

  /// An empty form for a new endpoint.
  function startNew() {
    editing = null;
    keptNotes = [];
    name = tag = mark = "";
    scope = "all";
    shared = write = create = endsOn = false;
    ends = inMonth();
  }

  /// Makes the endpoint of the form, or saves the changes of the endpoint that the form shows.
  async function save(e) {
    e.preventDefault();
    const r = endpointSpec({ name, scope, tag, openNote, keptNotes, shared, write, create, ends: endsOn ? endOfDay(ends) : null, mark });
    if (r.error) {
      message = r.error;
      return;
    }
    if (editing) {
      const saved = await act(() => call("changeEndpoint", editing.id, r.spec));
      if (saved) {
        message = `Saved ${saved.name}. Its address stays: ${saved.url}`;
        startNew();
      }
      return;
    }
    const made = await act(() => call("createEndpoint", r.spec));
    if (made) {
      message = `Made ${made.name}. Its address: ${made.url}`;
      startNew();
    }
  }

  async function copy(text, done) {
    try {
      await navigator.clipboard.writeText(text);
      message = done;
    } catch {
      message = `Copy this: ${text}`;
    }
  }

  /// The preset nyx24 (F125): one endpoint for the nyx24 service and the agents, with the scope
  /// #nyx24, change and create, and the mark nyx24. Its long token is for the service only: it
  /// adds captures and deletes the parsed ones (F126).
  async function nyx24() {
    const made = await act(() => call("createEndpoint", { preset: "nyx24" }));
    if (!made) return;
    message = `Made ${made.name}. Connect Claude and ChatGPT to ${made.url}: they sign in with OAuth. Give the token below to the nyx24 service.`;
    await newToken(made);
  }

  async function newToken(ep) {
    const t = await act(() => call("endpointToken", ep.id));
    if (t) token = { name: ep.name, token: t };
  }

  async function showLog(ep) {
    if (log?.id === ep.id) {
      log = null;
      return;
    }
    try {
      const calls = await call("endpointLog", ep.id);
      const ids = [...new Set(calls.map((c) => c.note).filter(Boolean))];
      const rows = ids.length ? await call("rows", ids) : [];
      const titles = new Map(rows.map((r) => [r.id, r.title]));
      log = { id: ep.id, name: ep.name, lines: calls.map((c) => callLine(c, (id) => titles.get(id))) };
    } catch (e) {
      message = `The server did not answer: ${e.message}`;
    }
  }

  async function remove(ep) {
    deleting = null;
    if (log?.id === ep.id) log = null;
    if (editing?.id === ep.id) startNew();
    await act(() => call("deleteEndpoint", ep.id));
    message = `Deleted ${ep.name}.`;
  }

  onMount(async () => {
    dialog.showModal();
    server = (await call("server")) || "";
    await load();
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="sheet settings" aria-label="Settings" onclose={onclose} onclick={(e) => e.target === dialog && dialog.close()}>
  <h2>Settings</h2>

  <section aria-label="Text">
    <div class="grid">
      <label for="set-theme">Theme</label>
      <select id="set-theme" value={settings.theme} onchange={(e) => set({ theme: e.currentTarget.value })}>
        {#each THEMES as [value, title] (value)}
          <option {value}>{title}</option>
        {/each}
      </select>
      <span></span>

      <label for="set-font">Font</label>
      <select id="set-font" value={settings.font} onchange={(e) => set({ font: e.currentTarget.value })}>
        {#each FONTS as [value, title] (value)}
          <option {value}>{title}</option>
        {/each}
      </select>
      <span></span>

      <label for="set-size">Font size</label>
      <input id="set-size" type="range" min={LIMITS.fontSize[0]} max={LIMITS.fontSize[1]} step="1" value={settings.fontSize} oninput={(e) => set({ fontSize: Number(e.currentTarget.value) })} />
      <span class="value">{settings.fontSize} px</span>

      <label for="set-height">Line height</label>
      <input id="set-height" type="range" min={LIMITS.lineHeight[0]} max={LIMITS.lineHeight[1]} step="0.05" value={settings.lineHeight} oninput={(e) => set({ lineHeight: Number(e.currentTarget.value) })} />
      <span class="value">{settings.lineHeight.toFixed(2)}</span>

      <label for="set-width">Line width</label>
      <input id="set-width" type="range" min={LIMITS.lineWidth[0]} max={LIMITS.lineWidth[1]} step="1" disabled={settings.lineWidth === null} value={settings.lineWidth ?? 72} oninput={(e) => set({ lineWidth: Number(e.currentTarget.value) })} />
      <span class="value">{settings.lineWidth === null ? "full" : `${settings.lineWidth} characters`}</span>

      <span></span>
      <label class="check"><input type="checkbox" checked={settings.lineWidth === null} onchange={(e) => set({ lineWidth: e.currentTarget.checked ? null : 72 })} /> Use the full width</label>
      <span></span>

      <span></span>
      <button type="button" class="reset" onclick={() => set({ font: DEFAULTS.font, fontSize: DEFAULTS.fontSize, lineHeight: DEFAULTS.lineHeight, lineWidth: DEFAULTS.lineWidth })}>Reset text to defaults</button>
      <span></span>

      <span class="label">Markdown</span>
      <label class="check"><input type="checkbox" checked={hide} onchange={onhide} /> Hide outside the line of the cursor</label>
      <span></span>

      <span class="label">Read mode</span>
      <label class="check"><input type="checkbox" checked={readModeOn()} onchange={(e) => setReadModeOn(e.currentTarget.checked)} /> Open a note for reading; Edit makes it editable</label>
      <span></span>

      <span class="label">Format bar</span>
      <label class="check"><input type="checkbox" checked={bar} onchange={(e) => setFormatBarShown(e.currentTarget.checked)} /> Show the bar of the common commands under a note</label>
      <span></span>
    </div>
  </section>

  <h3>Reminders</h3>
  <section aria-label="Reminders">
    <div class="row">
      {#if reminders === "granted"}
        <span class="hint">On. A task with a date, such as - [ ] call Anna @2026-12-22 14:30, shows a notification at that time while chaoz is open in a tab.</span>
      {:else if reminders === "denied"}
        <span class="hint">The browser blocks the notifications of this page. Allow them in the settings of the browser.</span>
      {:else}
        <button onclick={async () => (reminders = await allowReminders())}>Allow Notifications</button>
        <span class="hint">A task with a date, such as - [ ] call Anna @2026-12-22 14:30, shows a notification at that time while chaoz is open in a tab.</span>
      {/if}
    </div>
    <div class="row">
      <label class="check"><input type="checkbox" checked={soundOn()} onchange={(e) => setSoundOn(e.currentTarget.checked)} /> Play a chime</label>
      <button onclick={playChime}>Play</button>
    </div>
  </section>

  <h3>Backup</h3>
  <section aria-label="Backup">
    <div class="row">
      <button onclick={() => backupAll(call).then((m) => (message = m), (e) => (message = `The backup failed: ${e.message ?? e}`))}>Back Up All Notes</button>
      <span class="hint">A zip file with each note as Markdown, the archive, and the attachments.</span>
    </div>
  </section>

  <h3>Account</h3>
  <section aria-label="Account">
    {#if sync.signedIn}
      <p>You are signed in as <strong>{sync.user}</strong>{server ? ` on ${server}` : ""}.</p>
      <div class="row">
        {#if server}
          <a class="button" href="{server}/account" target="_blank" rel="noopener">Open the Account Page</a>
        {/if}
        <button onclick={onsignout}>Sign Out</button>
      </div>
      <p class="hint">The account page lists your devices and agents, from where they connect, and removes one.</p>
    {:else}
      <p>The notes are on this device only. Sign in to sync them and to connect an AI agent.</p>
      <div class="row"><button onclick={onsignin}>Sign In</button></div>
    {/if}
  </section>

  {#if sync.signedIn}
    <h3>AI Endpoints</h3>
    <section aria-label="AI Endpoints" class="endpoints">
      <p class="hint">An agent of Claude or ChatGPT connects to the address of an endpoint. A new endpoint can only read.</p>
      {#if endpoints === null}
        <p>Getting the endpoints from the server…</p>
      {:else if !endpoints.length}
        <p>No endpoint yet.</p>
      {:else}
        <ul>
          {#each endpoints as ep (ep.id)}
            <li data-endpoint={ep.name}>
              <div class="head">
                <label class="check" title={ep.enabled ? "Turn the endpoint off" : "Turn the endpoint on"}>
                  <input type="checkbox" aria-label="{ep.name} is on" checked={ep.enabled} onchange={() => act(() => call("changeEndpoint", ep.id, { enabled: !ep.enabled }))} />
                </label>
                <strong>{ep.name}</strong>
                <span class="meta">{scopeText(ep)} · {rightsText(ep)}{ep.has_token ? " · token" : ""}</span>
              </div>
              <div class="row">
                <button aria-pressed={editing?.id === ep.id} onclick={() => (editing?.id === ep.id ? startNew() : edit(ep))}>Edit</button>
                <button onclick={() => copy(ep.url, `Copied ${ep.url}`)}>Copy Address</button>
                <button onclick={() => newToken(ep)}>New Token…</button>
                {#if ep.has_token}
                  <button onclick={() => act(() => call("dropEndpointToken", ep.id)).then(() => (message = `The token of ${ep.name} stopped.`))}>Stop Token</button>
                {/if}
                <button aria-pressed={log?.id === ep.id} onclick={() => showLog(ep)}>Show Log</button>
                <button onclick={() => (deleting = ep.id)}>Delete</button>
              </div>
              {#if deleting === ep.id}
                <div class="confirm" role="alert">
                  <span>Delete the endpoint {ep.name}? Each agent of this endpoint loses its access at once.</span>
                  <button onclick={() => remove(ep)}>Delete</button>
                  <button onclick={() => (deleting = null)}>Cancel</button>
                </div>
              {/if}
              {#if log?.id === ep.id}
                <pre class="log" aria-label="The calls of {ep.name}">{log.lines.length ? log.lines.join("\n") : "No call yet."}</pre>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      {#if token}
        <div class="token" role="alert">
          <p>The token of <strong>{token.name}</strong>. Give it to the agent as a bearer token. It shows only now. A new token stops the old one.</p>
          <div class="row">
            <input aria-label="The token" readonly value={token.token} onfocus={(e) => e.currentTarget.select()} />
            <button onclick={() => copy(token.token, "Copied the token.").then(() => (token = null))}>Copy and Close</button>
            <button onclick={() => (token = null)}>Close</button>
          </div>
        </div>
      {/if}

      {#if !endpoints?.some((ep) => ep.preset === "nyx24")}
        <div class="row preset">
          <button onclick={nyx24}>Make the nyx24 Endpoint</button>
          <span class="hint">For the game data of nyx24: the notes with #nyx24 only. The token uploads captures; Claude and ChatGPT connect with OAuth.</span>
        </div>
      {/if}

      <form class="grid" onsubmit={save} aria-label={editing ? `Change ${editing.name}` : "New endpoint"}>
        <span class="label">{editing ? `Change ${editing.name}` : "New endpoint"}</span>
        <span></span>
        <span></span>
        <label for="ep-name">Name</label>
        <input id="ep-name" placeholder="Claude" autocomplete="off" bind:value={name} />
        <span></span>
        <label for="ep-scope">Scope</label>
        <div class="row tight">
          <select id="ep-scope" bind:value={scope}>
            {#each SCOPES as [value, title] (value)}
              <option {value}>{title}</option>
            {/each}
            {#if keptNotes.length}
              <option value="kept">{keptNotes.length === 1 ? "Its 1 note" : `Its ${keptNotes.length} notes`}</option>
            {/if}
          </select>
          {#if scope === "tag"}
            <input aria-label="The tag" placeholder="tag" autocomplete="off" bind:value={tag} />
          {/if}
        </div>
        <span></span>
        <span></span>
        <label class="check"><input type="checkbox" bind:checked={shared} /> Include the notes that other users share</label>
        <span></span>
        <span class="label">Rights</span>
        <label class="check"><input type="checkbox" bind:checked={write} /> Can change notes</label>
        <span></span>
        <span></span>
        <label class="check"><input type="checkbox" bind:checked={create} /> Can create notes</label>
        <span></span>
        <span></span>
        <div class="row tight">
          <label class="check"><input type="checkbox" bind:checked={endsOn} /> Ends on</label>
          <input type="date" aria-label="The end date" disabled={!endsOn} bind:value={ends} />
        </div>
        <span></span>
        <label for="ep-mark">Mark tag</label>
        <input id="ep-mark" placeholder="ai-assisted" autocomplete="off" bind:value={mark} />
        <span></span>
        <span></span>
        <span class="hint">The server adds this tag to each note that the agent creates or changes. Empty: no tag.</span>
        <span></span>
        <span></span>
        <div class="row tight">
          <button>{editing ? "Save Changes" : "Make Endpoint"}</button>
          {#if editing}
            <button type="button" onclick={startNew}>Cancel</button>
          {/if}
        </div>
        <span></span>
      </form>
    </section>
  {/if}

  <p class="message" role="status">{message}</p>
  <div class="end"><button onclick={() => dialog.close()}>Close</button></div>
</dialog>

<style>
  .settings {
    width: min(680px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    overflow: auto;
  }

  h3 {
    margin: 18px 0 6px;
    font-size: 13px;
    font-weight: 600;
  }

  .grid {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr) 9em;
    gap: 8px 10px;
    align-items: center;
  }

  .grid > label:not(.check),
  .label {
    text-align: right;
  }

  .value,
  .hint,
  .meta {
    color: var(--secondary-text);
    font-size: 12px;
  }

  .reset {
    justify-self: start;
  }

  .check {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .row.tight input {
    flex: 1;
  }

  ul {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
  }

  li {
    padding: 8px 0;
    border-bottom: 1px solid var(--selected-row);
  }

  .head {
    display: flex;
    gap: 8px;
    align-items: baseline;
    margin-bottom: 6px;
  }

  .confirm,
  .token {
    margin: 8px 0;
    padding: 8px 10px;
    border: 1px solid var(--blood-red);
    border-radius: 6px;
  }

  .confirm {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  .token input {
    flex: 1;
    font-family: var(--mono);
  }

  .log {
    max-height: 200px;
    overflow: auto;
    margin: 8px 0 0;
    padding: 8px;
    border-radius: 6px;
    background: var(--background);
    font: 11px/1.4 var(--mono);
    white-space: pre-wrap;
  }

  .message {
    min-height: 1.3em;
    overflow-wrap: anywhere;
  }

  a.button {
    padding: 5px 10px;
    border: 1px solid var(--selected-row);
    border-radius: 6px;
    background: var(--background);
    color: var(--text);
    text-decoration: none;
  }
</style>
