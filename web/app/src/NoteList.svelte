<script>
  // The list of notes: the title in bold, two lines of the text, and the date of the change
  // (NoteList.swift of the app).
  import { address } from "./lib/files.js";

  let { rows, selected, onselect, onmenu, oncreate } = $props();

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

  /// Up and Down select the note before and after, as in the app.
  function keys(e) {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step || !rows.length) return;
    e.preventDefault();
    const at = rows.findIndex((r) => r.id === selected);
    const next = rows[Math.min(rows.length - 1, Math.max(0, at + step))];
    onselect(next.id, false);
    document.getElementById(`note-${next.id}`)?.scrollIntoView({ block: "nearest" });
  }
</script>

<section class="list">
  <header>
    <button class="menu" aria-label="Views" onclick={onmenu}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M4 12h16M4 17h16" /></svg>
    </button>
    <span class="space"></span>
    <button class="new" aria-label="New note" title="New note (Alt+N)" onclick={oncreate}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
    </button>
  </header>
  {#if rows.length}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <ul role="listbox" aria-label="Notes" tabindex="0" aria-activedescendant={selected ? `note-${selected}` : undefined} onkeydown={keys}>
      {#each rows as r (r.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <li id="note-{r.id}" role="option" aria-selected={r.id === selected} class:selected={r.id === selected} onclick={() => onselect(r.id)}>
          <strong>{r.title}</strong>
          <p>{r.detail}</p>
          {#if r.images.length}
            <!-- Up to three images of the note, as in the app (F032). -->
            <div class="images">
              {#each r.images as hash (hash)}
                {#await address(hash) then src}
                  <img {src} alt="" />
                {/await}
              {/each}
            </div>
          {/if}
          <time datetime={new Date(r.changed).toISOString()}>{dateText(r.changed)}</time>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="none">No notes</p>
  {/if}
</section>

<style>
  .list {
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--panel);
    border-left: 1px solid var(--background);
    border-right: 1px solid var(--background);
  }

  header {
    height: 52px;
    flex: none;
    display: flex;
    align-items: center;
    padding: 0 10px;
  }

  .menu {
    display: none;
    border: 0;
    background: none;
    padding: 8px;
    cursor: pointer;
  }

  .space {
    flex: 1;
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
    padding: 0 6px 12px;
    overflow-y: auto;
    flex: 1;
    outline: none;
  }

  li {
    position: relative;
    padding: 10px 12px 12px;
    border-radius: 6px;
    cursor: default;
    /* A row that is not near the screen costs no layout. */
    content-visibility: auto;
    contain-intrinsic-size: auto 92px;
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
    margin: 2px 0 8px;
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
    gap: 6px;
    height: 44px;
    margin-bottom: 8px;
  }

  .images img {
    width: 44px;
    height: 44px;
    object-fit: cover;
    border-radius: 4px;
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
