<script>
  // The view Game Builds of a note of nyx24 (F124, ADR-050), a preset of the outline as Watch
  // Tracker is. A profile note shows the character at a glance: the header, the grid of the
  // equipped slots, the skills, the paragon boards, and the inbox of the captures. An inbox note
  // shows only the inbox. The outline of the note stays in the view Outline.
  //
  // Keys: 1–9 select a slot, e edits the item of the slot, n enters a new item for it (the old
  // one moves under History), c compares it, d d deletes the capture in focus. Each change is steps of `outline_edit`, so the core checks each block.
  import { tick } from "svelte";
  import GameItemCard from "./GameItemCard.svelte";
  import GameItemForm from "./GameItemForm.svelte";
  import { KEEP_DAYS, SLOTS, blockText, captures, gameKind, keepText, profile, utcMinute } from "./lib/gamedata.js";
  import { getImageAddress } from "./lib/editor.js";

  /// `model`: the Outline of the note. `version` changes after each change of the outline.
  /// `run(steps)` sends steps to the store of the note and reads the outline again; it throws the
  /// reason of a refusal. `inbox()` gives { model, run } of the inbox note for a profile, or null.
  /// `sizeOf(hash)` gives the bytes of an attachment on this device, or null.
  /// `fetchImages(note)` gets the images of an inbox note, which the sync leaves on the server (F127).
  let { model, version = 0, title, readOnly = false, run, inbox = null, sizeOf = null, fetchImages = null } = $props();

  const kind = $derived((version, gameKind(model.tags())));
  const p = $derived((version, kind === "profile" ? profile(model.note) : null));
  let selected = $state(null);
  let comparing = $state(false);
  let form = $state(null);
  let problem = $state("");
  let region;
  let pendingD = false;

  // The inbox: the note itself, or the inbox note of the user for a profile.
  let box = $state(null);
  let boxVersion = $state(0);
  let bytes = $state(null);
  // The images of the captures that are not on this device, and a Sync Images that runs.
  let absent = $state(0);
  let fetching = $state(false);
  const list = $derived((boxVersion, version, box ? captures(box.model.note) : []));

  async function loadInbox() {
    if (kind === "inbox") box = { model, run };
    else if (kind === "profile" && inbox) box = await inbox();
    else box = null;
    boxVersion++;
  }
  $effect(() => {
    kind;
    version;
    loadInbox();
  });
  // The bytes of the captures on this device.
  $effect(() => {
    const hashes = list.map((c) => c.hash).filter(Boolean);
    if (!sizeOf) return void ((bytes = null), (absent = 0));
    Promise.all(hashes.map((h) => sizeOf(h))).then((sizes) => {
      bytes = sizes.reduce((a, b) => a + (b ?? 0), 0);
      absent = sizes.filter((s) => s === null).length;
    });
  });

  async function syncImages() {
    if (!fetchImages || !box || fetching) return;
    fetching = true;
    try {
      await fetchImages(box.model.note.id);
    } catch (e) {
      problem = `Sync Images failed: ${e?.message ?? e}`;
    } finally {
      fetching = false;
      boxVersion++;
    }
  }

  const shown = $derived(p ? SLOTS.filter(([slot], i) => i < 10 || p.equipped[slot]) : []);

  export function focus() {
    region?.focus({ preventScroll: true });
  }

  function others(slot) {
    const { history, inventory } = p.bySlot(slot);
    return [...history.map((entry) => ({ label: "Old", entry })), ...inventory.map((entry) => ({ label: "Inventory", entry }))].filter((o) => o.entry.data);
  }

  /// Writes an item or the goal: the same block as an agent, the check of the core, and the move
  /// of an older item of the slot under History.
  async function save({ title: name, data, place }) {
    const text = blockText(name, data);
    const note = model.note.id;
    const node = form.entry?.node;
    const section = form.kind === "goal" ? "Build goal" : node ? null : place;
    const steps = [];
    let target = node?.id;
    if (node) steps.push(["text", node.id, text]);
    else {
      const sec = p.sections[section];
      if (sec) steps.push(["create", "last", sec.id, text, ""]);
      else steps.push(["create", "last", note, section, ""], ["create", "last", "$0", text, ""]);
      target = sec ? "$0" : "$1";
    }
    steps.push(["check", target], ["settle", note, utcMinute()]);
    await run(steps);
    form = null;
    await tick();
    focus();
  }

  /// The form for the item of the slot; with `fresh`, or for an empty slot, a new item.
  function editSlot(slot, fresh = false) {
    if (readOnly) return;
    const entry = fresh ? null : (p.equipped[slot] ?? null);
    form = { kind: "item", slot, entry, data: entry?.data ?? null, title: entry?.title ?? "" };
  }

  async function purge(ids) {
    if (!box || readOnly || !ids.length) return;
    problem = "";
    try {
      await box.run(ids.map((id) => ["purge", id]));
    } catch (e) {
      problem = e?.message || String(e);
    }
    await loadInbox();
  }

  async function keep(c) {
    if (!box || readOnly) return;
    await box.run([["text", c.node.id, keepText(c.node.text, Date.now() + KEEP_DAYS * 24 * 3600 * 1000)]]);
    await loadInbox();
  }

  function keys(event) {
    if (form || event.metaKey || event.ctrlKey || event.altKey || event.target.closest("input, select, textarea")) return;
    const k = event.key;
    if (p && /^[1-9]$/.test(k) && shown[+k - 1]) {
      selected = shown[+k - 1][0];
      pendingD = false;
    } else if (p && k === "e" && selected) editSlot(selected);
    else if (p && k === "n" && selected) editSlot(selected, true);
    else if (p && k === "c" && selected) comparing = !comparing;
    else if (k === "d") {
      const id = document.activeElement?.closest("[data-capture]")?.dataset.capture;
      if (!id) return;
      if (pendingD) {
        pendingD = false;
        purge([id]);
      } else {
        pendingD = true;
        setTimeout(() => (pendingD = false), 1000);
      }
    } else if (k === "Escape" && selected) selected = null;
    else return;
    event.preventDefault();
  }

  function thumb(img, hash) {
    let current = hash;
    const load = () => getImageAddress(current).then((src) => (img.src = src), () => img.removeAttribute("src"));
    const arrived = ({ detail }) => (detail === current || detail === "*") && load();
    addEventListener("chaoz-attachment", arrived);
    load();
    return {
      update(next) {
        current = next;
        load();
      },
      destroy: () => removeEventListener("chaoz-attachment", arrived),
    };
  }

  const megabytes = (n) => (n < 1024 * 1024 ? `${Math.round(n / 1024)} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`);
  const STATES = { pending: "Pending", parsed: "Parsed", soon: "Expires soon" };
  const when = (ms) => (ms ? new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" }) : "");
</script>

<!-- The keys of the view work anywhere in it, as in the outline. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="game" role="region" aria-label="Game Builds" tabindex="-1" bind:this={region} onkeydown={keys}>
  <h1>{title}</h1>
  {#if problem}<p class="error" role="alert">{problem}</p>{/if}

  {#if p}
    <header class="character">
      {#if p.character}
        <p class="stats">
          <strong>{p.character.name ?? p.character.class}</strong>
          {#if p.character.name}<span>{p.character.class}</span>{/if}
          {#if p.character.level}<span>Level {p.character.level}</span>{/if}
          {#if p.character.paragon_level}<span>Paragon {p.character.paragon_level}</span>{/if}
          {#if p.character.world_tier}<span>World Tier {p.character.world_tier}</span>{/if}
        </p>
      {:else}
        <p class="meta">No character yet: an agent adds it from a capture of the character screen.</p>
      {/if}
      <div class="goal">
        <h2>Build goal</h2>
        {#if p.goal?.data}
          <p><strong>{p.goal.data.name}</strong>{#if p.goal.data.guide} · <a href={p.goal.data.guide} target="_blank" rel="noreferrer noopener">Guide</a>{/if}</p>
          {#if p.goal.data.affixes?.length}
            <ol class="wanted">{#each p.goal.data.affixes as a, i (i)}<li>{#if a.greater}★ {/if}{a.text}{#if a.slot} <span class="meta">({a.slot})</span>{/if}</li>{/each}</ol>
          {/if}
          {#if p.goal.data.stats?.length}
            <p class="meta">{p.goal.data.stats.map((s) => `${s.name}: ${s.value}`).join(" · ")}</p>
          {/if}
        {:else}
          <p class="meta">No build goal yet.</p>
        {/if}
        {#if !readOnly}
          <button onclick={() => (form = { kind: "goal", entry: p.goal, data: p.goal?.data ?? null, title: p.goal?.title ?? "" })}>{p.goal ? "Edit the goal" : "Set a goal"}</button>
        {/if}
      </div>
    </header>

    <section aria-label="Equipped">
      <h2>Equipped</h2>
      <div class="grid">
        {#each shown as [slot, label], i (slot)}
          <GameItemCard
            {label}
            entry={p.equipped[slot] ?? null}
            key={i < 9 ? i + 1 : null}
            selected={selected === slot}
            expanded={selected === slot}
            comparing={selected === slot && comparing}
            others={selected === slot ? others(slot) : []}
            {readOnly}
            onselect={() => (selected = selected === slot ? null : slot)}
            onedit={() => editSlot(slot)}
            onnew={() => editSlot(slot, true)}
          />
        {/each}
      </div>
      {#if selected && !comparing}<p class="meta hint">Press c to compare, e to edit, n for a new item.</p>{/if}
      {#if p.invalid.length}<p class="error">{p.invalid.length} item(s) in Equipped have no valid block: see the outline.</p>{/if}
    </section>

    <section aria-label="Skills">
      <h2>Skills</h2>
      {#if p.bar.length}
        <ol class="bar">{#each p.bar as s (s.node.id)}<li><strong>{s.data.name}</strong>{#if s.data.rank != null} <span class="meta">rank {s.data.rank}</span>{/if}</li>{/each}</ol>
      {:else}
        <p class="meta">No skills yet.</p>
      {/if}
      {#if p.keyPassive}<p><span class="meta">Key passive:</span> <strong>{p.keyPassive.data.name}</strong></p>{/if}
      {#if p.passives.length}<p><span class="meta">Passives:</span> {p.passives.map((s) => (s.data.rank != null ? `${s.data.name} ${s.data.rank}` : s.data.name)).join(", ")}</p>{/if}
    </section>

    <section aria-label="Paragon">
      <h2>Paragon</h2>
      {#if p.paragon.length}
        <ol class="paragon">{#each p.paragon as b (b.node.id)}<li><strong>{b.data.board}</strong>{#if b.data.glyph} · {b.data.glyph}{#if b.data.glyph_level != null} {b.data.glyph_level}{/if}{/if}</li>{/each}</ol>
      {:else}
        <p class="meta">No paragon boards yet.</p>
      {/if}
    </section>
  {/if}

  {#if kind === "inbox" || box}
    <section aria-label="Inbox" class="inbox">
      <h2>Inbox</h2>
      <p class="meta">
        {list.length} {list.length === 1 ? "capture" : "captures"}{#if bytes !== null} · {megabytes(bytes)} on this device{/if}
        · {list.filter((c) => c.state === "parsed").length} parsed
        {#if absent}· {absent} {absent === 1 ? "image" : "images"} on the server only{/if}
      </p>
      {#if fetchImages && absent}
        <button onclick={syncImages} disabled={fetching} title="The sync leaves the images of the captures on the server. Get them to this device.">{fetching ? "Syncing Images…" : "Sync Images"}</button>
      {/if}
      {#if !readOnly && list.some((c) => c.state === "parsed")}
        <button class="danger" onclick={() => purge(list.filter((c) => c.state === "parsed").map((c) => c.node.id))}>Delete all parsed</button>
      {/if}
      <ul class="captures">
        {#each list as c (c.node.id)}
          <li class="capture {c.state}" data-capture={c.node.id}>
            {#if c.hash}<img use:thumb={c.hash} alt={c.title} />{/if}
            <div>
              <strong>{c.title}</strong>
              <p class="meta"><span class="state">{STATES[c.state]}</span>{#if c.expires} · until {when(c.expires)}{/if}{#if c.meta?.source} · {c.meta.source}{/if}</p>
              {#if !readOnly}
                <div class="actions">
                  <button onclick={() => keep(c)} title={`Keep it ${KEEP_DAYS} more days`}>Keep</button>
                  <button class="danger" onclick={() => purge([c.node.id])} title="Delete it for good (d d)">Delete</button>
                </div>
              {/if}
            </div>
          </li>
        {:else}
          <li class="meta">The inbox is empty.</li>
        {/each}
      </ul>
    </section>
  {:else if kind === "profile"}
    <p class="meta">The inbox of the captures is in the note with the tag #nyx24/inbox.</p>
  {/if}
</div>

{#if form}
  <GameItemForm kind={form.kind} data={form.data} title={form.title} slot={form.slot ?? "ring1"} onsave={save} oncancel={() => ((form = null), focus())} />
{/if}

<style>
  .game {
    box-sizing: border-box;
    flex: 1;
    min-height: 0;
    overflow: auto;
    color: var(--text);
    padding: 18px max(16px, calc((100% - 960px) / 2)) 40px;
    font: 14px/1.45 var(--sans, system-ui);
    overflow-wrap: anywhere;
  }
  .game:focus { outline: none; }
  h1 { margin: 0 0 14px; font-size: 24px; }
  h2 { margin: 0 0 8px; font-size: 15px; }
  section { margin-top: 22px; }
  .character { display: grid; gap: 10px; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); }
  .stats { display: flex; flex-wrap: wrap; gap: 4px 12px; margin: 0; font-size: 15px; }
  .stats span { color: var(--secondary-text); }
  .goal p { margin: 2px 0; }
  .wanted { margin: 4px 0; padding-inline-start: 20px; }
  .grid { display: grid; gap: 8px; grid-template-columns: repeat(auto-fill, minmax(min(100%, 190px), 1fr)); }
  .meta { color: var(--secondary-text); margin: 4px 0; }
  .hint { font-size: 12px; }
  .bar, .paragon { display: flex; flex-wrap: wrap; gap: 6px; list-style: none; padding: 0; margin: 0; counter-reset: bar; }
  .bar li, .paragon li { border: 1px solid color-mix(in srgb, currentColor 18%, transparent); border-radius: 8px; padding: 4px 10px; counter-increment: bar; }
  .bar li::before { content: counter(bar) " "; color: var(--secondary-text); font-size: 11px; }
  button { font: inherit; color: inherit; cursor: pointer; background: var(--panel); border: 1px solid color-mix(in srgb, currentColor 25%, transparent); border-radius: 6px; padding: 3px 10px; }
  .danger { color: var(--blood-red); }
  .captures { list-style: none; padding: 0; margin: 10px 0 0; display: grid; gap: 8px; grid-template-columns: repeat(auto-fill, minmax(min(100%, 260px), 1fr)); }
  .capture { display: grid; grid-template-columns: 72px 1fr; gap: 8px; border: 1px solid color-mix(in srgb, currentColor 18%, transparent); border-radius: 10px; padding: 8px; }
  .capture:focus-within { outline: 2px solid color-mix(in srgb, currentColor 40%, transparent); }
  .capture img { width: 72px; height: 72px; object-fit: cover; border-radius: 6px; background: color-mix(in srgb, currentColor 8%, transparent); }
  .capture img:not([src]) { visibility: hidden; }
  .capture .state { font-weight: 600; }
  .parsed .state { color: #2e9d55; }
  .soon .state { color: #c98a00; }
  .actions { display: flex; gap: 6px; margin-top: 4px; }
  .error { color: var(--blood-red); }
</style>
