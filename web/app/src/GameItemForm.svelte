<script>
  // The form of a manual entry in a profile of nyx24 (F124): an item, or the build goal. It
  // writes the same block ```nyx24 as an agent, and the core checks it in the same step.
  import { tick, untrack } from "svelte";
  import { AFFIX_SUGGESTIONS, RARITIES, SLOTS } from "./lib/gamedata.js";

  /// `kind`: "item" or "goal". `data`: the block to change, or null. `slot`: the slot of a new
  /// item. `onsave({ title, data, place })` writes it and throws with the reason of a refusal.
  let { kind, data = null, title = "", slot = "ring1", onsave, oncancel } = $props();

  const row = (a = {}) => ({ text: a.text ?? "", value: a.value ?? "", min: a.min ?? "", max: a.max ?? "", greater: !!a.greater, slot: a.slot ?? "" });
  // The form starts from the values when it opens; a change of the props does not reset it.
  const start = untrack(() => data ?? {});
  let name = $state(untrack(() => start.name ?? title ?? ""));
  let itemSlot = $state(untrack(() => start.slot ?? slot));
  let rarity = $state(start.rarity ?? "legendary");
  let power = $state(start.item_power ?? "");
  let affixes = $state((start.affixes ?? []).map(row));
  let tempers = $state((start.tempers ?? []).map(row));
  let aspect = $state(start.aspect?.name ?? "");
  let aspectText = $state(start.aspect?.text ?? "");
  let place = $state("Equipped");
  let guide = $state(start.guide ?? "");
  let wanted = $state((start.affixes ?? []).map(row));
  let stats = $state((start.stats ?? []).map((s) => ({ name: s.name ?? "", value: s.value ?? "" })));
  let error = $state("");
  let saving = $state(false);
  let first;

  $effect(() => {
    tick().then(() => first?.focus());
  });

  const num = (v) => (v === "" || v === null || Number.isNaN(Number(v)) ? undefined : Number(v));
  const clean = (o) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined && v !== "" && !(Array.isArray(v) && !v.length)));
  const affix = (a) => clean({ text: a.text.trim(), value: num(a.value), min: num(a.min), max: num(a.max), greater: a.greater || undefined });

  /// The block from the fields. Fields of the old block that the form does not show stay.
  function build() {
    if (kind === "goal") {
      return clean({
        ...start,
        type: "goal",
        name: name.trim(),
        guide: guide.trim(),
        affixes: wanted.filter((a) => a.text.trim()).map((a) => clean({ text: a.text.trim(), slot: a.slot || undefined, greater: a.greater || undefined })),
        stats: stats.filter((s) => s.name.trim()).map((s) => ({ name: s.name.trim(), value: num(s.value) ?? s.value })),
      });
    }
    return clean({
      ...start,
      type: "item",
      slot: itemSlot,
      name: name.trim(),
      rarity,
      item_power: num(power),
      affixes: affixes.filter((a) => a.text.trim()).map(affix),
      tempers: tempers.filter((a) => a.text.trim()).map(affix),
      aspect: aspect.trim() ? clean({ ...(start.aspect ?? {}), name: aspect.trim(), text: aspectText.trim() }) : undefined,
    });
  }

  async function save(event) {
    event.preventDefault();
    if (!name.trim()) {
      error = "The name is necessary.";
      return;
    }
    saving = true;
    error = "";
    try {
      await onsave({ title: name.trim(), data: build(), place });
    } catch (e) {
      error = e?.message || String(e);
    } finally {
      saving = false;
    }
  }

  function keys(event) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      oncancel();
    }
  }
</script>

{#snippet rows(list, label, suggestions, withSlot = false, withRange = true)}
  <fieldset>
    <legend>{label}</legend>
    {#each list as a, i (i)}
      <div class="row">
        <input aria-label={`${label} ${i + 1}: text`} placeholder="Text" list={suggestions} bind:value={a.text} />
        {#if withSlot}
          <select aria-label={`${label} ${i + 1}: slot`} bind:value={a.slot}>
            <option value="">Any slot</option>
            {#each SLOTS as [value, text] (value)}<option {value}>{text}</option>{/each}
          </select>
        {:else}
          <input class="n" aria-label={`${label} ${i + 1}: value`} placeholder="Value" inputmode="decimal" bind:value={a.value} />
          {#if withRange}
            <input class="n" aria-label={`${label} ${i + 1}: minimum`} placeholder="Min" inputmode="decimal" bind:value={a.min} />
            <input class="n" aria-label={`${label} ${i + 1}: maximum`} placeholder="Max" inputmode="decimal" bind:value={a.max} />
          {/if}
        {/if}
        <label class="check"><input type="checkbox" bind:checked={a.greater} /> Greater</label>
        {#if withSlot}
          <button type="button" aria-label={`Move ${label} ${i + 1} up`} disabled={i === 0} onclick={() => list.splice(i - 1, 0, ...list.splice(i, 1))}>↑</button>
        {/if}
        <button type="button" aria-label={`Remove ${label} ${i + 1}`} onclick={() => list.splice(i, 1)}>×</button>
      </div>
    {/each}
    <button type="button" onclick={() => list.push(row())}>Add</button>
  </fieldset>
{/snippet}

<div class="backdrop" role="presentation">
  <!-- Escape anywhere in the form closes it. -->
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form class="form" aria-label={kind === "goal" ? "Build goal" : "Item"} onsubmit={save} onkeydown={keys}>
    <h2>{kind === "goal" ? "Build goal" : data ? "Edit the item" : "New item"}</h2>
    <label>Name <input bind:this={first} bind:value={name} required /></label>
    {#if kind === "goal"}
      <label>Guide <input type="url" placeholder="https://" bind:value={guide} /></label>
      {@render rows(wanted, "Wanted affix", "", true)}
      <fieldset>
        <legend>Stats to reach</legend>
        {#each stats as s, i (i)}
          <div class="row">
            <input aria-label={`Stat ${i + 1}: name`} placeholder="Stat" bind:value={s.name} />
            <input class="n" aria-label={`Stat ${i + 1}: value`} placeholder="Value" bind:value={s.value} />
            <button type="button" aria-label={`Remove stat ${i + 1}`} onclick={() => stats.splice(i, 1)}>×</button>
          </div>
        {/each}
        <button type="button" onclick={() => stats.push({ name: "", value: "" })}>Add</button>
      </fieldset>
    {:else}
      <div class="row">
        <label>Slot
          <select bind:value={itemSlot}>{#each SLOTS as [value, text] (value)}<option {value}>{text}</option>{/each}</select>
        </label>
        <label>Rarity
          <select bind:value={rarity}>{#each RARITIES as r (r)}<option value={r}>{r}</option>{/each}</select>
        </label>
        <label>Item power <input class="n" inputmode="numeric" bind:value={power} /></label>
        {#if !data}
          <label>Put in
            <select bind:value={place}><option>Equipped</option><option>Inventory</option></select>
          </label>
        {/if}
      </div>
      <datalist id="game-affixes">{#each AFFIX_SUGGESTIONS[itemSlot] ?? [] as a (a)}<option value={a}></option>{/each}</datalist>
      {@render rows(affixes, "Affix", "game-affixes")}
      {@render rows(tempers, "Temper", "game-affixes", false, false)}
      <label>Aspect <input bind:value={aspect} /></label>
      <label>Aspect text <input bind:value={aspectText} /></label>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="buttons">
      <button type="button" onclick={() => oncancel()}>Cancel</button>
      <button type="submit" class="primary" disabled={saving}>{saving ? "Saving…" : "Save"}</button>
    </div>
  </form>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 20; display: grid; place-items: center; background: color-mix(in srgb, #000 35%, transparent); padding: 12px; }
  .form {
    box-sizing: border-box;
    width: min(640px, 100%);
    max-height: 100%;
    overflow: auto;
    display: grid;
    gap: 10px;
    padding: 16px;
    border-radius: 12px;
    background: var(--background);
    color: var(--text);
    font: 14px/1.4 var(--sans, system-ui);
    box-shadow: 0 10px 40px color-mix(in srgb, #000 40%, transparent);
  }
  h2 { margin: 0; font-size: 17px; }
  label { display: grid; gap: 2px; font-size: 12px; color: var(--secondary-text); }
  .check { display: flex; align-items: center; gap: 4px; }
  input, select, button { font: inherit; color: inherit; background: var(--panel); border: 1px solid color-mix(in srgb, currentColor 25%, transparent); border-radius: 6px; padding: 4px 6px; min-width: 0; }
  input { font-size: 14px; color: var(--text); }
  .row { display: flex; flex-wrap: wrap; gap: 6px; align-items: end; }
  .row > input:first-child { flex: 1 1 180px; }
  .n { width: 5.5em; }
  fieldset { border: 1px solid color-mix(in srgb, currentColor 15%, transparent); border-radius: 8px; display: grid; gap: 6px; padding: 8px; }
  legend { font-size: 12px; color: var(--secondary-text); }
  fieldset > button { justify-self: start; }
  button { cursor: pointer; }
  .buttons { display: flex; justify-content: flex-end; gap: 8px; }
  .primary { background: var(--text); color: var(--background); }
  .error { color: var(--blood-red); margin: 0; }
</style>
