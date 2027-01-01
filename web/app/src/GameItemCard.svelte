<script>
  // One item of a profile of nyx24 (F124): name, rarity, item power, affixes with a mark on
  // greater affixes, aspect and tempers. Expanded, it also shows the ranges of the affixes and a
  // compare with each older item of the slot (History) and each item of the slot in Inventory.
  import { compare } from "./lib/gamedata.js";

  /// `entry`: { node, title, data } or null for an empty slot. `others`: [{ label, entry }] to
  /// compare with. `key`: the number key that selects the slot, if any.
  let { label, entry, key = null, selected = false, expanded = false, comparing = false, others = [], readOnly = false, onselect, onedit, onnew } = $props();
  const d = $derived(entry?.data ?? null);

  const affixText = (a) => (typeof a.value === "number" && !a.text.includes(String(a.value)) ? `${a.text} (${a.value})` : a.text);
  const range = (a) => (typeof a.min === "number" && typeof a.max === "number" ? `${a.min}–${a.max}` : "");
  const sign = (n) => (n > 0 ? `+${n}` : `${n}`);
</script>

{#snippet affixes(list, kind)}
  {#if list?.length}
    <ul class="affixes {kind}">
      {#each list as a, i (i)}
        <li class:greater={a.greater}>
          {#if a.greater}<span class="ga" title="Greater affix" aria-label="Greater affix">★</span>{/if}
          <span>{affixText(a)}</span>
          {#if expanded && range(a)}<span class="range" title="The range of the affix">{range(a)}</span>{/if}
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<article class="item {d?.rarity ?? 'empty'}" class:selected class:expanded aria-label={`${label}: ${entry ? entry.title : "empty"}`}>
  <button class="head" aria-pressed={selected} onclick={() => onselect?.()} title={key ? `Select with ${key}` : "Select"}>
    <span class="slot">{label}{#if key}<kbd>{key}</kbd>{/if}</span>
    {#if entry}
      <strong class="name">{entry.title}</strong>
      {#if d}
        <span class="meta">{d.rarity}{#if d.item_power} · {d.item_power} power{/if}</span>
      {:else}
        <span class="meta invalid">The block is not valid: see the outline.</span>
      {/if}
    {:else}
      <span class="meta">Empty</span>
    {/if}
  </button>
  {#if d}
    {@render affixes(d.implicits, "implicit")}
    {@render affixes(d.affixes, "affix")}
    {#if d.tempers?.length}<p class="label">Tempers</p>{@render affixes(d.tempers, "temper")}{/if}
    {#if d.aspect}<p class="aspect">{d.aspect.name}{#if expanded && d.aspect.text}: {d.aspect.text}{/if}</p>{/if}
    {#if expanded && d.sockets?.length}<p class="meta">Sockets: {d.sockets.join(", ")}</p>{/if}
    {#if expanded && (d.time || d.replaced)}<p class="meta">{#if d.time}Seen {d.time}{/if}{#if d.replaced} · replaced {d.replaced}{/if}</p>{/if}
  {/if}
  {#if expanded && !readOnly}
    <div class="actions">
      {#if entry}<button onclick={() => onedit?.()}>Edit <kbd>e</kbd></button>{/if}
      <button onclick={() => onnew?.()}>New item <kbd>n</kbd></button>
    </div>
  {/if}
  {#if expanded && comparing}
    <div class="compare" role="region" aria-label={`Compare ${label}`}>
      {#each others as o (o.entry.node.id)}
        <h4>{o.label}: {o.entry.title}</h4>
        <table>
          <thead><tr><th scope="col">Stat</th><th scope="col">Now</th><th scope="col">{o.label}</th><th scope="col">Change</th></tr></thead>
          <tbody>
            {#each compare(d, o.entry.data) as row (row.text)}
              <tr>
                <td>{#if row.greater}<span class="ga" aria-label="Greater affix">★</span>{/if}{row.text}</td>
                <td>{row.now ?? "—"}</td>
                <td>{row.old ?? "—"}</td>
                <td class:up={row.delta > 0} class:down={row.delta < 0}>{row.delta === null ? "" : sign(row.delta)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <p class="meta">No older item and no item in Inventory for this slot.</p>
      {/each}
    </div>
  {/if}
</article>

<style>
  .item {
    /* The rarity colors read on the light and the dark theme; the rarity is also in words. */
    --common: color-mix(in srgb, currentColor 45%, transparent);
    --magic: #3f7fd9;
    --rare: #c9a400;
    --legendary: #e0781f;
    --unique: #b08a4a;
    --mythic: #a35fd6;
    --rarity: var(--common);
    border: 1px solid var(--border, color-mix(in srgb, currentColor 18%, transparent));
    border-left: 4px solid var(--rarity);
    border-radius: 10px;
    padding: 8px 10px;
    min-width: 0;
  }
  .magic { --rarity: var(--magic); }
  .rare { --rarity: var(--rare); }
  .legendary { --rarity: var(--legendary); }
  .unique { --rarity: var(--unique); }
  .mythic { --rarity: var(--mythic); }
  .empty { border-style: dashed; border-left-width: 1px; }
  .selected { outline: 2px solid var(--rarity); outline-offset: 1px; }
  .expanded { grid-column: 1 / -1; }
  button { border: 0; background: none; font: inherit; color: inherit; cursor: pointer; padding: 0; text-align: start; }
  .head { display: grid; gap: 1px; width: 100%; }
  .slot { font-size: 11px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--secondary-text); display: flex; gap: 6px; align-items: center; }
  .name { color: var(--rarity); }
  .common .name, .empty .name { color: var(--text); }
  .meta { color: var(--secondary-text); font-size: 12px; margin: 2px 0; }
  .invalid { color: var(--blood-red); }
  kbd { font: 10px var(--mono, monospace); border: 1px solid color-mix(in srgb, currentColor 25%, transparent); border-radius: 3px; padding: 0 3px; }
  .affixes { list-style: none; margin: 6px 0 0; padding: 0; font-size: 13px; }
  .affixes li { display: flex; gap: 6px; }
  .implicit { color: var(--secondary-text); border-bottom: 1px solid color-mix(in srgb, currentColor 12%, transparent); padding-bottom: 4px; }
  .ga { color: var(--legendary); }
  .greater { font-weight: 600; }
  .range { margin-inline-start: auto; color: var(--secondary-text); font-variant-numeric: tabular-nums; }
  .label { margin: 6px 0 0; font-size: 11px; color: var(--secondary-text); }
  .aspect { margin: 6px 0 0; font-size: 13px; color: var(--legendary); }
  .actions { margin-top: 8px; }
  .actions button { border: 1px solid color-mix(in srgb, currentColor 25%, transparent); border-radius: 6px; padding: 3px 8px; }
  .compare { margin-top: 10px; overflow-x: auto; }
  h4 { margin: 8px 0 4px; font-size: 13px; }
  table { border-collapse: collapse; font-size: 12px; width: 100%; }
  th, td { text-align: start; padding: 2px 8px 2px 0; border-bottom: 1px solid color-mix(in srgb, currentColor 10%, transparent); }
  td:nth-child(n + 2) { font-variant-numeric: tabular-nums; white-space: nowrap; }
  .up { color: #2e9d55; }
  .down { color: var(--blood-red); }
</style>
