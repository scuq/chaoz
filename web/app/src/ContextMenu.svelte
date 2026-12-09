<script>
  // The menu of a right click on a note in the list (F080): a list of commands at the place of
  // the click. A click outside, Escape, or a command closes it. Up and Down move, Return runs.
  import { onMount, tick } from "svelte";

  /// `items`: [{ title, run }] or "-" for a line between groups.
  let { x, y, items, onclose } = $props();
  let menu;

  onMount(async () => {
    await tick();
    // The menu stays in the window.
    const r = menu.getBoundingClientRect();
    if (r.right > innerWidth) menu.style.left = `${Math.max(4, innerWidth - r.width - 4)}px`;
    if (r.bottom > innerHeight) menu.style.top = `${Math.max(4, innerHeight - r.height - 4)}px`;
    menu.querySelector("button")?.focus();
  });

  function run(item) {
    onclose();
    item.run();
  }

  function keys(e) {
    const buttons = [...menu.querySelectorAll("button")];
    const i = buttons.indexOf(document.activeElement);
    if (e.key === "Escape") onclose();
    else if (e.key === "ArrowDown") buttons[(i + 1) % buttons.length]?.focus();
    else if (e.key === "ArrowUp") buttons[(i - 1 + buttons.length) % buttons.length]?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onmousedown={(e) => menu && !menu.contains(e.target) && onclose()} onblur={onclose} />

<div class="context" role="menu" tabindex="-1" bind:this={menu} style:left="{x}px" style:top="{y}px" onkeydown={keys} oncontextmenu={(e) => e.preventDefault()}>
  {#each items as item, i (i)}
    {#if item === "-"}
      <hr />
    {:else}
      <button role="menuitem" onclick={() => run(item)}>{item.title}</button>
    {/if}
  {/each}
</div>

<style>
  .context {
    position: fixed;
    z-index: 50;
    min-width: 200px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    background: var(--panel);
    border: 1px solid var(--selected-row);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.35);
    font: 13px/1.3 var(--sans);
  }
  button {
    text-align: left;
    padding: 5px 10px;
    border: 0;
    border-radius: 5px;
    background: none;
    color: var(--text);
    font: inherit;
    cursor: default;
  }
  button:hover,
  button:focus-visible {
    background: var(--selected-row);
    outline: none;
  }
  hr {
    width: calc(100% - 12px);
    margin: 4px 6px;
    border: 0;
    border-top: 1px solid var(--selected-row);
  }
</style>
