<script>
  // The palette (principle 3): one field that finds each note and each command. It shows the
  // key of each command, so that the user learns the keys (principle 5).
  import { onMount } from "svelte";

  /// `commands` are { title, key, run }. `search(text)` gives a promise of the rows of the notes
  /// for a text, the newest notes for an empty text.
  let { commands, search, onnote, onclose } = $props();
  let dialog = $state(null);
  let text = $state("");
  let notes = $state([]);
  let at = $state(0);
  let asked = 0;

  // A command matches if it has each word of the text.
  let found = $derived.by(() => {
    const words = text.toLowerCase().split(/\s+/).filter(Boolean);
    return commands.filter((c) => words.every((w) => c.title.toLowerCase().includes(w)));
  });
  let entries = $derived([...found.map((command) => ({ command })), ...notes.map((note) => ({ note }))]);
  // The selected entry is always in the list, also when the notes of a new text are fewer.
  let current = $derived(Math.max(0, Math.min(at, entries.length - 1)));

  async function look(value) {
    text = value;
    at = 0;
    const mine = ++asked;
    const rows = await search(value);
    if (mine === asked) notes = rows;
  }

  function run(entry) {
    if (!entry) return;
    onclose();
    if (entry.command) entry.command.run();
    else onnote(entry.note);
  }

  function keys(e) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      // Never below the first entry, also while the notes of the text are on their way.
      at = Math.max(0, Math.min(entries.length - 1, current + (e.key === "ArrowDown" ? 1 : -1)));
      document.getElementById(`palette-${at}`)?.scrollIntoView({ block: "nearest" });
      e.preventDefault();
    } else if (e.key === "Enter") {
      run(entries[current]);
      e.preventDefault();
    }
  }

  onMount(() => {
    dialog.showModal();
    look("");
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="palette" aria-label="Find a note or a command" onclose={onclose} onclick={(e) => e.target === dialog && onclose()}>
  <input
    type="text"
    placeholder="Find a note or a command"
    aria-label="Find a note or a command"
    role="combobox"
    aria-expanded="true"
    aria-controls="palette-list"
    aria-activedescendant={entries.length ? `palette-${current}` : undefined}
    autocomplete="off"
    spellcheck="false"
    value={text}
    oninput={(e) => look(e.currentTarget.value)}
    onkeydown={keys}
  />
  <ul id="palette-list" role="listbox">
    {#each entries as entry, i}
      <li id="palette-{i}" role="option" aria-selected={i === current} class:selected={i === current} onclick={() => run(entry)}>
        {#if entry.command}
          <span class="title">{entry.command.title}</span>
          <kbd>{entry.command.key ?? ""}</kbd>
        {:else}
          <span class="title">{entry.note.title}</span>
          <span class="detail">{entry.note.detail}</span>
        {/if}
      </li>
    {/each}
    {#if !entries.length}
      <li class="none">No note and no command</li>
    {/if}
  </ul>
</dialog>

<style>
  .palette {
    width: min(560px, calc(100vw - 32px));
    margin: 12vh auto 0;
    padding: 8px;
    border: 1px solid var(--selected-row);
    border-radius: 10px;
    background: var(--panel);
    color: var(--text);
  }

  .palette::backdrop {
    background: rgba(0, 0, 0, 0.35);
  }

  input {
    width: 100%;
    box-sizing: border-box;
    height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: 6px;
    background: var(--background);
    color: var(--text);
    font: 15px var(--sans);
  }

  ul {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    max-height: 50vh;
    overflow-y: auto;
  }

  li {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 6px;
    cursor: default;
  }

  li.selected {
    background: var(--selected-row);
  }

  .title {
    flex: none;
    max-width: 60%;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .detail {
    flex: 1;
    min-width: 0;
    color: var(--secondary-text);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  kbd {
    margin-left: auto;
    color: var(--secondary-text);
    font: 12px var(--mono);
  }

  .none {
    color: var(--secondary-text);
  }
</style>
