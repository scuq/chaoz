<script>
  // The list of notes: a search field, and for each note the title in bold, two lines of the
  // text, and the date of the change (NoteList.swift of the app). The list draws only the rows
  // near the screen, so that a store with many notes costs no more than a small one (F055).
  import { address } from "./lib/files.js";

  /// `ids` are the notes of the view, and `rowMap` has the rows that the page got so far.
  /// `found` is the list of a search, or null. `onneed(from, to)` asks for the rows of a range.
  let { ids, rowMap, found, query, selected, onselect, onneed, onsearch, onmenu, oncreate, oncontext = () => {} } = $props();

  // Each row has this height, so that the place of a row needs no measure.
  const ROW = 92;
  const AROUND = 6;
  let list = $state(null);
  let top = $state(0);
  let height = $state(800);

  let count = $derived(found ? found.length : ids.length);
  let from = $derived(Math.max(0, Math.floor(top / ROW) - AROUND));
  let to = $derived(Math.min(count, Math.ceil((top + height) / ROW) + AROUND));
  let rows = $derived.by(() => {
    const out = [];
    for (let i = from; i < to; i++) {
      const id = found ? found[i].id : ids[i];
      out.push({ id, row: found ? found[i] : rowMap[id] });
    }
    return out;
  });

  $effect(() => {
    if (!found) onneed(from, to);
  });

  const time = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
  const day = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short" });
  const dayAndYear = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short", year: "numeric" });

  /// The time for a change of today, the day for this year, else the day and the year.
  function dateText(ms) {
    const d = new Date(ms);
    const now = new Date();
    if (d.toDateString() === now.toDateString()) return time.format(d);
    return (d.getFullYear() === now.getFullYear() ? day : dayAndYear).format(d);
  }

  /// Who shares a note, for its row (F057).
  function shareText(sh) {
    if (sh.role === "owner") return sh.members === 1 ? "Shared with 1 user" : `Shared with ${sh.members} users`;
    return `${sh.owner} · ${sh.role === "write" ? "can edit" : "read-only"}`;
  }

  const idAt = (i) => (found ? found[i]?.id : ids[i]);
  const indexOf = (id) => (found ? found.findIndex((r) => r.id === id) : ids.indexOf(id));

  /// Shows the row `i`: the list scrolls only if the row is not on the screen.
  function reveal(i) {
    if (!list) return;
    if (i * ROW < list.scrollTop) list.scrollTop = i * ROW;
    else if ((i + 1) * ROW > list.scrollTop + list.clientHeight) list.scrollTop = (i + 1) * ROW - list.clientHeight;
  }

  /// Up and Down select the note before and after, as in the app.
  function keys(e) {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step || !count) return;
    e.preventDefault();
    const next = Math.min(count - 1, Math.max(0, indexOf(selected) + step));
    onselect(idAt(next), false);
    reveal(next);
  }

  /// In the search field: Down and Return go to the list, and Escape ends the search.
  function searchKeys(e) {
    if (e.key === "Escape" && query) {
      onsearch("");
      e.preventDefault();
    } else if ((e.key === "ArrowDown" || e.key === "Enter") && count) {
      if (indexOf(selected) < 0) onselect(idAt(0), false);
      list?.focus();
      e.preventDefault();
    }
  }
</script>

<section class="list">
  <header>
    <button class="menu" aria-label="Views" onclick={onmenu}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M4 12h16M4 17h16" /></svg>
    </button>
    <input type="search" placeholder="Search notes" aria-label="Search notes" autocomplete="off" spellcheck="false" value={query} oninput={(e) => onsearch(e.currentTarget.value)} onkeydown={searchKeys} />
    <button class="new" aria-label="New note" title="New note (Alt+N)" onclick={oncreate}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
    </button>
  </header>
  {#if count}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <ul
      bind:this={list}
      bind:clientHeight={height}
      role="listbox"
      aria-label="Notes"
      tabindex="0"
      aria-activedescendant={selected ? `note-${selected}` : undefined}
      style:--before="{from * ROW}px"
      style:--after="{(count - to) * ROW}px"
      onscroll={(e) => (top = e.currentTarget.scrollTop)}
      onkeydown={keys}
    >
      {#each rows as { id, row } (id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="note-{id}" role="option" aria-selected={id === selected} class:selected={id === selected} onclick={() => onselect(id)} oncontextmenu={(e) => (e.preventDefault(), oncontext(id, e.clientX, e.clientY))}>
          {#if row}
            <div class="words">
              <strong>{row.title}</strong>
              <p>{row.detail}</p>
              <time datetime={new Date(row.changed).toISOString()}>{dateText(row.changed)}</time>
              {#if row.share}<span class="shared">{shareText(row.share)}</span>{/if}
            </div>
            {#if row.images.length}
              <!-- Up to two images of the note, at the side of the row. -->
              <div class="images">
                {#each row.images.slice(0, 2) as hash (hash)}
                  {#await address(hash) then src}
                    <img {src} alt="" />
                  {/await}
                {/each}
              </div>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="none">{found ? "No note has these words" : "No notes"}</p>
  {/if}
</section>

<style>
  .list {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    background: var(--panel);
    border-left: 1px solid var(--background);
    border-right: 1px solid var(--background);
  }

  header {
    height: 52px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px;
  }

  input {
    flex: 1;
    min-width: 0;
    height: 28px;
    padding: 0 12px;
    border: 1px solid var(--selected-row);
    border-radius: 14px;
    background: var(--background);
    color: var(--text);
    font: inherit;
  }

  input::placeholder {
    color: var(--secondary-text);
  }

  .menu {
    display: none;
    border: 0;
    background: none;
    padding: 8px;
    cursor: pointer;
  }

  .new {
    border: 0;
    background: none;
    padding: 8px;
    border-radius: 6px;
    cursor: pointer;
  }

  .new svg,
  .menu svg {
    display: block;
    width: 20px;
    height: 20px;
    fill: none;
    stroke: var(--text);
    stroke-width: 1.6;
    stroke-linecap: round;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0 6px;
    overflow-y: auto;
    flex: 1;
    outline: none;
  }

  /* The room of the rows that the list does not draw, above and below. */
  ul::before,
  ul::after {
    content: "";
    display: block;
  }

  ul::before {
    height: var(--before);
  }

  ul::after {
    height: var(--after);
  }

  li {
    position: relative;
    display: flex;
    gap: 10px;
    box-sizing: border-box;
    height: 92px;
    padding: 10px 12px;
    border-radius: 6px;
    cursor: default;
    overflow: hidden;
  }

  .words {
    flex: 1;
    min-width: 0;
  }

  /* A thin line under each row that is not selected, as in the app. */
  li:not(.selected)::after {
    content: "";
    position: absolute;
    left: 12px;
    right: 6px;
    bottom: 0;
    height: 1px;
    background: var(--selected-row);
  }

  li.selected {
    background: var(--selected-row);
  }

  li.selected::before {
    content: "";
    position: absolute;
    left: 0;
    top: 8px;
    bottom: 8px;
    width: 3px;
    background: var(--blood-red);
  }

  ul:focus-visible li.selected {
    outline: 2px solid var(--blood-red);
    outline-offset: -2px;
  }

  strong {
    display: block;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  p {
    margin: 2px 0 6px;
    height: 2.7em;
    color: var(--secondary-text);
    font-size: 12px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .images {
    display: flex;
    gap: 4px;
    align-items: center;
  }

  .images img {
    width: 44px;
    height: 44px;
    object-fit: cover;
    border-radius: 4px;
  }

  .shared {
    margin-left: 8px;
    color: var(--secondary-text);
    font-size: 11px;
  }

  time {
    color: var(--secondary-text);
    font-size: 11px;
  }

  .none {
    margin: 24px 18px;
    height: auto;
    font-size: 13px;
  }

  @media (max-width: 860px) {
    .menu {
      display: block;
    }
  }
</style>
