<script>
  // The history of a note (F057, F034), as the history window of the app: the versions on the
  // server with the time, the author, and what changed. The user reads a version, compares it
  // with the note now, and restores it.
  import { onMount } from "svelte";

  let { note, title, readOnly, call, onclose } = $props();
  let dialog = $state(null);
  let list = $state([]);
  let message = $state("Getting the versions from the server…");
  let chosen = $state(null);
  let shown = $state(null);
  let compare = $state(false);

  const time = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
  const dayTime = new Intl.DateTimeFormat(undefined, { year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit" });

  /// The time and the author of a version, with a mark for an agent.
  function heading(v) {
    const at = new Date(v.at_ms);
    const when = at.toDateString() === new Date().toDateString() ? time.format(at) : dayTime.format(at);
    return `${when}  ·  ${v.author || "before the history"}${v.agent ? " (agent)" : ""}`;
  }

  async function load() {
    try {
      list = await call("versions", note);
      message = list.length ? "" : "The server has no version of this note yet.";
    } catch (e) {
      message = `The history needs the server: ${e.message}`;
    }
  }

  async function choose(v) {
    chosen = v;
    shown = null;
    try {
      shown = await call("version", note, v.seq);
    } catch (e) {
      message = `The server did not give this version: ${e.message}`;
    }
  }

  async function restore() {
    if (!chosen || readOnly) return;
    await call("restore", note, chosen.seq);
    message = "Restored. The next sync sends the change.";
    shown = await call("version", note, chosen.seq);
  }

  async function save() {
    try {
      const seq = await call("saveVersion", note);
      // The list first: its load clears the message.
      await load();
      message = seq === null ? "The note did not change after the last version." : `Saved as version ${seq}.`;
    } catch (e) {
      message = `The server refused: ${e.message}`;
    }
  }

  onMount(() => {
    dialog.showModal();
    load();
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="sheet history" aria-label="History of {title}" onclose={onclose} onclick={(e) => e.target === dialog && dialog.close()}>
  <h2>History of {title}</h2>
  {#if message}<p role="status">{message}</p>{/if}
  <div class="parts">
    <ul role="listbox" aria-label="Versions">
      {#each list as v (v.seq)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li role="option" aria-selected={chosen?.seq === v.seq} class:selected={chosen?.seq === v.seq} onclick={() => choose(v)}>
          <strong>{heading(v)}</strong>
          <span>{v.summary}</span>
        </li>
      {/each}
    </ul>
    <div class="version">
      {#if shown}
        {#if compare}
          <pre class="diff">{#each shown.diff as [kind, text]}<span class={kind}>{kind === "added" ? "+ " : kind === "removed" ? "− " : "  "}{text}
</span>{/each}</pre>
        {:else}
          <pre>{shown.markdown}</pre>
        {/if}
      {:else if chosen}
        <p>Getting the version…</p>
      {:else}
        <p>Select a version.</p>
      {/if}
    </div>
  </div>
  <div class="end">
    <label><input type="checkbox" bind:checked={compare} /> Compare with the note now</label>
    <span class="space"></span>
    <button onclick={save}>Save version</button>
    <button disabled={!shown || readOnly} title={readOnly ? "Read-only: you cannot restore a version of this note." : ""} onclick={restore}>Restore this version</button>
    <button onclick={() => dialog.close()}>Close</button>
  </div>
</dialog>

<style>
  .history {
    width: min(860px, calc(100vw - 32px));
  }

  .parts {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 12px;
    height: 55vh;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
  }

  li {
    padding: 6px 8px;
    border-radius: 6px;
    cursor: default;
  }

  li.selected {
    background: var(--selected-row);
  }

  li strong {
    display: block;
    font-weight: 600;
  }

  li span {
    color: var(--secondary-text);
    font-size: 12px;
  }

  .version {
    overflow: auto;
    background: var(--background);
    border-radius: 6px;
    padding: 8px 12px;
  }

  pre {
    margin: 0;
    font: 13px/1.45 var(--mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .diff .same {
    color: var(--secondary-text);
  }

  .diff .added {
    background: var(--selected-row);
  }

  .diff .removed {
    color: var(--blood-red);
    text-decoration: line-through;
  }

  .space {
    flex: 1;
  }
</style>
