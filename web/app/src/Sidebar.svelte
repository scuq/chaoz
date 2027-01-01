<script>
  // The sidebar: the fixed views of the notes, then the tags (Sidebar.swift of the app).
  let { entry, tags, onselect, children } = $props();

  const fixed = [
    ["all", "All Notes", "M4 5h16v14H4zM7 10h10M7 14h6"],
    ["untagged", "Untagged", "M4 12V5h7l9 9-7 7zM8 9h.01M4 4l16 16"],
    ["todo", "Todo", "M5 5h14v14H5zM8.5 12l2.5 2.5 4.5-5"],
    // The open tasks of the agents: tasks that start with @ai (ADR-047).
    ["aitodo", "AI Todo", "M5 5h14v14H5zM8.5 12l2.5 2.5 4.5-5M19 2l.8 1.7L21.5 4.5l-1.7.8L19 7l-.8-1.7-1.7-.8 1.7-.8z"],
    ["today", "Today", "M4 6h16v13H4zM4 10h16M8 4v3M16 4v3"],
    ["pinned", "Pinned", "M9 4h6l-1 6 3 3H7l3-3zM12 13v7"],
    ["shared", "Shared", "M9 11a3 3 0 100-6 3 3 0 000 6zM3 19c0-3 3-5 6-5s6 2 6 5M17 11a2.5 2.5 0 100-5M21 19c0-2.500-1.500-4-4-4.500"],
    ["archived", "Archive", "M4 5h16v4H4zM5.500 9v10h13V9M10 13h4"],
    // The notes of the agents, with the tag #ai-memory (ADR-044).
    ["memory", "AI Memory", "M9 4a3 3 0 00-3 3 3 3 0 00-2 5 3 3 0 002 5 3 3 0 006 0V7a3 3 0 00-3-3zM15 4a3 3 0 013 3 3 3 0 012 5 3 3 0 01-2 5 3 3 0 01-6 0"],
    // The game data notes of nyx24, with the tag #nyx24 (ADR-050).
    ["game", "Game Builds", "M6 9h12a3 3 0 013 3v3a3 3 0 01-5.200 2L14.500 16h-5L8.200 17A3 3 0 013 15v-3a3 3 0 013-3zM8 11v3M6.500 12.500h3M15 12h.010M17 14h.010"],
    ["trash", "Trash", "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13M10 11v6M14 11v6"],
  ];
</script>

<nav class="sidebar" aria-label="Views">
  <ul>
    {#each fixed as [filter, title, icon]}
      <li>
        <button class:selected={entry.filter === filter} aria-current={entry.filter === filter} onclick={() => onselect({ filter, tag: "" })}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={icon} /></svg>
          {title}
        </button>
      </li>
    {/each}
  </ul>
  {#if tags.length}
    <h2>Tags</h2>
    <ul>
      {#each tags as [name]}
        <li>
          <button
            class:selected={entry.filter === "tag" && entry.tag === name}
            aria-current={entry.filter === "tag" && entry.tag === name}
            style:padding-left="{10 + 14 * (name.split('/').length - 1)}px"
            onclick={() => onselect({ filter: "tag", tag: name })}
          >
            <span class="hash" aria-hidden="true">#</span>
            {name.split("/").at(-1)}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {@render children?.()}
</nav>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    background: var(--sidebar);
    padding: 52px 9px 12px;
    overflow-y: auto;
    font-size: 14px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  h2 {
    margin: 22px 8px 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--secondary-text);
  }

  button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 6px 10px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  button.selected {
    background: var(--background);
    font-weight: 600;
  }

  svg {
    width: 16px;
    height: 16px;
    flex: none;
    fill: none;
    stroke: var(--secondary-text);
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .hash {
    width: 16px;
    text-align: center;
    color: var(--secondary-text);
    font-size: 16px;
  }
</style>
