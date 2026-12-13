<script>
  import { coverHash, detailText } from "./lib/cards.js";
  import { getImageAddress } from "./lib/editor.js";

  let { title, groups, readOnly, attach, ontoggle, oncover } = $props();
  let activeUpload = $state(null);
  let uploadError = $state("");
  let region;

  export function focus() {
    region?.focus({ preventScroll: true });
  }

  function poster(img, hash) {
    let current = hash;
    let request = 0;
    async function load() {
      const revision = ++request;
      try {
        const src = await getImageAddress(current);
        if (revision === request) img.src = src;
      } catch {
        if (revision === request) img.removeAttribute("src");
      }
    }
    const arrived = ({ detail }) => {
      if (detail === current || detail === "*") load();
    };
    addEventListener("chaoz-attachment", arrived);
    load();
    return {
      update(next) {
        current = next;
        load();
      },
      destroy() {
        request++;
        removeEventListener("chaoz-attachment", arrived);
      },
    };
  }

  async function saveCover(id, file) {
    if (!file || activeUpload || readOnly) return;
    if (file.type && !file.type.startsWith("image/")) {
      uploadError = "Choose an image for the cover.";
      return;
    }
    activeUpload = id;
    uploadError = "";
    try {
      await oncover(id, file);
    } catch (error) {
      uploadError = error.message || "Could not save the cover.";
    } finally {
      activeUpload = null;
    }
  }

</script>

{#snippet details(item)}
  <li>
    {detailText(item)}
    {#if item.children.length}
      <ul>{#each item.children as child (child.key)}{@render details(child)}{/each}</ul>
    {/if}
  </li>
{/snippet}

{#snippet seasonRow(season)}
  <div class="season">
    <strong>{season.title}</strong>
    <span class:watched={season.item.state === "done"}>{season.item.state === "done" ? "✓ Watched" : "Unwatched"}</span>
    {#if season.status}<span>{season.status}</span>{/if}
  </div>
  {#if season.detail}<p class="meta season-detail">{season.detail}</p>{/if}
{/snippet}

{#snippet card(entry)}
  {@const { item, title: name, kind, meta, seasons, notes, next } = entry}
  {@const cover = coverHash(item.text)}
  <article class="card" class:with-cover={cover || (attach && !readOnly)}>
    {#if cover || (attach && !readOnly)}
      <div class="cover">
        {#if cover}
          <img use:poster={cover} alt="" onerror={(event) => event.currentTarget.removeAttribute("src")} />
        {/if}
        {#if attach && !readOnly}
          <button
            class="cover-button"
            aria-label={`Choose, paste, or drop a cover for ${name}`}
            title="Choose, paste, or drop a cover"
            disabled={activeUpload !== null}
            onclick={(event) => event.currentTarget.nextElementSibling.click()}
            onpaste={(event) => {
              const file = event.clipboardData?.files[0];
              if (file) event.preventDefault();
              saveCover(item.id, file);
            }}
            ondragover={(event) => event.preventDefault()}
            ondrop={(event) => {
              event.preventDefault();
              saveCover(item.id, event.dataTransfer?.files[0]);
            }}
          >{activeUpload === item.id ? "Saving…" : cover ? "Change cover" : "Add cover"}</button>
          <input type="file" accept="image/*" hidden onchange={(event) => {
            const input = event.currentTarget;
            saveCover(item.id, input.files[0]);
            input.value = "";
          }} />
        {/if}
      </div>
    {/if}
    <div class="body">
      <h3>{name}</h3>
      {#if kind !== "card" && meta.length}<p class="meta">{meta.join(" · ")}</p>{/if}
      {#if kind === "series" && next}
        <div class="next">{@render seasonRow(next)}</div>
      {/if}
      {#if kind === "movie"}
        <button class="watch" class:watched={item.state === "done"} aria-pressed={item.state === "done"} disabled={readOnly} onclick={() => ontoggle(item)}>
          {item.state === "done" ? "✓ Watched" : "Unwatched"}
        </button>
      {/if}
      {#if seasons.length || notes.length || item.text.split("\n").slice(1).some((line) => detailText({text: line}))}
        <details>
          <summary>{seasons.length ? `All seasons (${seasons.length})` : "Details"}</summary>
          {#each seasons as season (season.item.key)}
            <div class="season-row">
              {@render seasonRow(season)}
              {#each detailText(season.item).split("\n").slice(1) as line}<p class="meta">{line}</p>{/each}
              {#if season.item.children.length}
                <ul>{#each season.item.children as child (child.key)}{@render details(child)}{/each}</ul>
              {/if}
            </div>
          {/each}
          {#each detailText(item).split("\n").slice(1) as line}<p class="meta">{line}</p>{/each}
          {#if notes.length}<ul>{#each notes as note (note.key)}{@render details(note)}{/each}</ul>{/if}
        </details>
      {/if}
    </div>
  </article>
{/snippet}

<div class="cards" role="region" aria-label="Outline cards" tabindex="-1" bind:this={region}>
  <h1>{title}</h1>
  {#if uploadError}<p class="error" role="alert">{uploadError}</p>{/if}
  {#each groups as group (group.title)}
    <section>
      {#if group.title}<h2>{group.title}</h2>{/if}
      {#each group.entries as entry (entry.item.key)}
        {@render card(entry)}
      {:else}
        {#if !group.finished?.length}<p class="meta">{group.title === "Movies" ? "No movies recorded yet." : "No items yet."}</p>{/if}
      {/each}
      {#if group.finished?.length}
        <details class="finished">
          <summary>Fully watched ({group.finished.length})</summary>
          {#each group.finished as entry (entry.item.key)}{@render card(entry)}{/each}
        </details>
      {/if}
    </section>
  {/each}
</div>

<style>
  .cards {
    box-sizing: border-box;
    flex: 1;
    min-height: 0;
    overflow: auto;
    color: var(--text);
    padding: 18px max(16px, calc((100% - 760px) / 2)) 40px;
    font: 14px/1.5 var(--sans, system-ui);
    overflow-wrap: anywhere;
  }

  h1 { margin: 0 0 22px; font-size: 24px; }
  h2 { margin: 0 0 10px; font-size: 15px; }
  h3 { margin: 0; font-size: 17px; }
  section + section { margin-top: 24px; }

  .card {
    display: grid;
    gap: 14px;
    border: 1px solid var(--border, color-mix(in srgb, currentColor 18%, transparent));
    border-radius: 12px;
    padding: 12px;
    margin-bottom: 8px;
  }

  .with-cover { grid-template-columns: minmax(0, clamp(56px, 16%, 100px)) minmax(0, 1fr); }

  .cover {
    display: grid;
    grid-template: 1fr / 1fr;
    align-self: start;
    aspect-ratio: 2 / 3;
    border-radius: 8px;
    overflow: hidden;
    background: color-mix(in srgb, currentColor 8%, transparent);
  }

  .cover img, .cover-button { grid-area: 1 / 1; }
  .cover img { width: 100%; height: 100%; min-height: 0; object-fit: cover; }
  .cover img:not([src]) { visibility: hidden; }

  button {
    border: 0;
    cursor: pointer;
    font: inherit;
    color: inherit;
  }

  .cover-button { align-self: end; padding: 5px 2px; font-size: 11px; background: var(--background); }
  .watch { margin-top: 8px; padding: 4px 8px; border-radius: 6px; background: color-mix(in srgb, currentColor 10%, transparent); }
  .watch:disabled { cursor: default; }
  .meta { color: var(--secondary-text); margin: 4px 0; white-space: pre-wrap; }
  .watched { font-weight: 600; }
  .next { margin-top: 8px; }
  .season { display: flex; flex-wrap: wrap; gap: 2px 10px; }
  .season span { color: var(--secondary-text); }
  .season-row { padding: 7px 0; }
  .season-detail { margin-top: 0; }
  details { margin-top: 8px; }
  summary { cursor: pointer; color: var(--secondary-text); }
  .finished > summary { margin-bottom: 8px; }
  ul { padding-inline-start: 18px; white-space: pre-wrap; }
  .error { color: var(--blood-red, var(--text)); }
</style>
