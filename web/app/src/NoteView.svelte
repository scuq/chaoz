<script>
  // One note in the editor (F053), with the font and the line width of the editor of the app.
  import { untrack } from "svelte";
  import { createEditor, runCommand } from "./lib/editor.js";

  /// `note` is { id, text, at } or null. `remote` is { text } when the store got a different
  /// text for this note from a different tab. `onedit(changes, text)` gets each change of the
  /// user and a function for the full text.
  /// `meta` is { readOnly, share } of the note: who shares it and the role of the user (F057).
  let { note, remote = null, meta = { readOnly: false, share: null }, signedIn = false, hide, saved, onedit, attach, onhide, onshare, onhistory, onback } = $props();

  /// The line of the header for a note that users share.
  let shareLine = $derived.by(() => {
    const sh = meta.share;
    if (!sh) return "";
    if (sh.role === "owner") return sh.members === 1 ? "Shared with 1 user" : `Shared with ${sh.members} users`;
    return sh.role === "write" ? `${sh.owner} shares this note with you. You can edit it.` : `${sh.owner} shares this note with you. You can read it.`;
  });
  let host = $state(null);
  let editor = null;

  // A new editor for each note. Only the id and the place start it, not each change.
  $effect(() => {
    const opened = note && { id: note.id, text: note.text, at: note.at, length: note.length, focus: note.focus };
    if (!host || !opened) return;
    const mine = createEditor({
      parent: host,
      text: opened.text,
      at: opened.at ?? 0,
      length: opened.length ?? 0,
      // The option of now: a change of it goes to the editor that runs, and makes no new one.
      hide: untrack(() => hide),
      readOnly: untrack(() => meta.readOnly),
      attach,
      onchange: (changes) => onedit(opened.id, changes, mine.text),
    });
    editor = mine;
    // A note that opens late does not take the keys from a field where the user types, such
    // as the search: the text would go into the note.
    const typing = document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
    if (opened.focus !== false && !typing) mine.focus();
    return () => {
      mine.destroy();
      if (editor === mine) editor = null;
    };
  });

  $effect(() => {
    // Read the option first: with no editor yet, the effect must still follow the option.
    const on = hide;
    editor?.setHide(on);
  });

  $effect(() => {
    if (remote) editor?.setText(remote.text);
  });

  $effect(() => {
    const on = meta.readOnly;
    editor?.setReadOnly(on);
  });

  /// The text of the editor now, and the editor for the tests.
  export const text = () => editor?.text() ?? "";
  export const focus = () => editor?.focus();
  export const view = () => editor?.view;
  /// Runs a command of the editor on the note that is open.
  export const command = (name) => editor && runCommand(editor.view, name);
</script>

<article class="note">
  <header>
    <button class="back" aria-label="Notes" onclick={onback}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
    </button>
    <span class="space"></span>
    {#if note}
      {#if shareLine}
        <span class="shared" class:locked={meta.readOnly}>{shareLine}</span>
      {/if}
      {#if signedIn}
        <button class="option" onclick={onshare}>Share</button>
        <button class="option" onclick={onhistory}>History</button>
      {/if}
      {#if saved === "not saved"}
        <span class="unsaved" role="alert">Not saved</span>
      {/if}
      <button class="option" aria-pressed={hide} title="Hide the Markdown characters (Alt+H)" onclick={onhide}>
        {hide ? "Markdown hidden" : "Markdown shown"}
      </button>
    {/if}
  </header>
  {#if note}
    <div class="editor" bind:this={host}></div>
  {:else}
    <p class="none">No note selected</p>
  {/if}
</article>

<style>
  .note {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--background);
  }

  header {
    height: 52px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 14px 0 10px;
  }

  .space {
    flex: 1;
  }

  .back {
    display: none;
    border: 0;
    background: none;
    padding: 8px;
    cursor: pointer;
  }

  .back svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: var(--text);
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .option {
    border: 0;
    background: none;
    padding: 6px 8px;
    border-radius: 6px;
    color: var(--secondary-text);
    font: 11px var(--mono);
    cursor: pointer;
  }

  .shared {
    color: var(--secondary-text);
    font-size: 12px;
  }

  .shared.locked {
    color: var(--text);
  }

  .unsaved {
    color: var(--blood-red);
    font-weight: 600;
  }

  .editor {
    flex: 1;
    min-height: 0;
  }

  .none {
    margin: 20vh auto;
    color: var(--secondary-text);
  }

  @media (max-width: 860px) {
    .back {
      display: block;
    }
  }
</style>
