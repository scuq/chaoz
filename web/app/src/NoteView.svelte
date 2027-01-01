<script>
  // One note in the editor (F053), with the font and the line width of the editor of the app.
  import { untrack } from "svelte";
  import { createEditor, runCommand, find as findIn } from "./lib/editor.js";
  import OutlineView from "./OutlineView.svelte";
  import { isTaskOrDoneLine } from "./lib/donenote.js";
  import { opensEditing } from "./lib/readmode.js";

  /// `note` is { id, text, at }, { id, outline } for a note with items (F058), or null. `remote` is { text } when the store got a different
  /// text for this note from a different tab. `onedit(changes, text)` gets each change of the
  /// user and a function for the full text.
  /// `meta` is { readOnly, share } of the note: who shares it and the role of the user (F057).
  let { game = null, note, remote = null, meta = { readOnly: false, share: null }, signedIn = false, hide, reading = undefined, saved, onedit, attach, onhide, onshare, onhistory, onback, onconvert, onoutline = () => {}, onfail = () => {}, onreread = async () => {}, onopen = () => {}, oncontext = () => {} } = $props();
  let outlineView = $state(null);

  /// The line of the header for a note that users share.
  let shareLine = $derived.by(() => {
    const sh = meta.share;
    if (!sh) return "";
    if (sh.role === "owner") return sh.members === 1 ? "Shared with 1 user" : `Shared with ${sh.members} users`;
    return sh.role === "write" ? `${sh.owner} shares this note with you. You can edit it.` : `${sh.owner} shares this note with you. You can read it.`;
  });
  let host = $state(null);
  let editor = null;

  // The read mode: each note that opens is for reading, except a new or empty one. Edit in the
  // header makes it editable; a tick of a task works in both modes.
  let editing = $state(true);
  let modeOf = null;
  $effect.pre(() => {
    const id = note?.id ?? null;
    if (id === modeOf) return;
    modeOf = id;
    editing = untrack(() => opensEditing(note));
  });
  /// Changes between the read mode and the edit mode. The edit mode puts the cursor in the note.
  export function setEditing(on) {
    editing = !!on;
    if (editing) queueMicrotask(() => (note?.outline ? outlineView?.focus() : editor?.focus()));
  }
  export const isEditing = () => editing;

  // A new editor for each note. Only the id and the place start it, not each change.
  $effect(() => {
    const opened = note && !note.outline && { id: note.id, text: note.text, at: note.at, length: note.length, focus: note.focus };
    if (!host || !opened) return;
    const mine = createEditor({
      parent: host,
      text: opened.text,
      at: opened.at ?? 0,
      length: opened.length ?? 0,
      // The option of now: a change of it goes to the editor that runs, and makes no new one.
      hide: untrack(() => hide),
      readOnly: untrack(() => meta.readOnly),
      editing: untrack(() => editing),
      attach,
      title: true,
      formatBar: true,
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

  $effect(() => {
    const on = editing;
    editor?.setEditing(on);
  });

  /// The text of the editor now, and the editor for the tests.
  export const text = () => (note?.outline ? note.outline.noteText : (editor?.text() ?? ""));
  export const focus = () => (note?.outline ? outlineView?.focus() : editor?.focus());
  export const view = () => (note?.outline ? outlineView?.editorView() : editor?.view);
  /// Runs a command of the editor on the note that is open, or on the row in the edit.
  export const command = (name) => (note?.outline ? outlineView?.command(name) : editor && runCommand(editor.view, name));
  /// Find in the note (F085): "show", "next", "previous", or "close", in the editor or the outline.
  export const find = (action = "show") => (note?.outline ? outlineView?.find(action) : editor && findIn(editor.view, action));
  /// A new copy of the outline from the store: the outline keeps its state (F058).
  export const reloadOutline = (next) => outlineView?.reload(next);
  /// The outline that shows, or null.
  export const outline = () => (note?.outline ? outlineView : null);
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
      {#if !meta.readOnly}
        <button class="option" title="Make the note {note.outline ? 'a text note' : 'an outline'} (Alt+O)" onclick={onconvert}>
          {note.outline ? "Outline" : "Text"}
        </button>
      {/if}
      {#if saved === "not saved"}
        <span class="unsaved" role="alert">Not saved</span>
      {/if}
      {#if editing}
        <button class="option" aria-pressed={hide} title="Hide the Markdown characters (Alt+H)" onclick={onhide}>
          {hide ? "Markdown hidden" : "Markdown shown"}
        </button>
      {/if}
      {#if !meta.readOnly}
        <button class="mode" class:done={editing} aria-pressed={editing} title={editing ? "Stop editing: the note is for reading" : "Edit the note"} onclick={() => setEditing(!editing)}>
          {editing ? "Done" : "Edit"}
        </button>
      {/if}
    {/if}
  </header>
  {#if note?.outline}
    {#key note.id}
      <OutlineView bind:this={outlineView} {game} {attach} {oncontext} model={note.outline} {hide} {reading} readOnly={meta.readOnly} readMode={!editing} focus={note.focus === false ? false : note.focus} onchange={onoutline} {onfail} reread={onreread} {onopen} />
    {/key}
  {:else if note}
    <!-- A right click on a task line puts the cursor there and opens the menu of done notes
         (F091). Elsewhere the menu of the browser opens. -->
    <div
      class="editor"
      role="presentation"
      bind:this={host}
      oncontextmenu={(e) => {
        const v = editor?.view;
        const pos = v?.posAtCoords({ x: e.clientX, y: e.clientY });
        if (!v || pos == null || e.shiftKey || !isTaskOrDoneLine(v.state.doc.lineAt(pos).text)) return;
        e.preventDefault();
        const sel = v.state.selection.main;
        if (sel.empty || pos < sel.from || pos > sel.to) v.dispatch({ selection: { anchor: pos } });
        oncontext(e.clientX, e.clientY);
      }}
    ></div>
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

  /* Edit and Done: a real button, so that a stray click in the text does not start an edit. */
  .mode {
    border: 1px solid var(--editor-pill);
    background: none;
    padding: 5px 14px;
    border-radius: 999px;
    color: var(--text);
    font: 600 12px var(--sans);
    cursor: pointer;
  }

  .mode:hover,
  .mode:focus-visible {
    background: var(--editor-pill);
    outline: none;
  }

  .mode.done {
    border-color: var(--blood-red);
    color: var(--blood-red);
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
