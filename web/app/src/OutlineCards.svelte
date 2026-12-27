<script>
  import { coverHash, detailText, rating, watchState } from "./lib/cards.js";
  import { getImageAddress } from "./lib/editor.js";

  /// `readOnly`: no change of the text (the read mode or a shared note), so no cover button.
  /// `canToggle`: a click on a watch mark or a star changes the item, also in the read mode.
  let { title, groups, readOnly, canToggle = !readOnly, attach, ontoggle, oncover, onrate } = $props();

  const LABELS = { watched: "Watched", partial: "Partly watched", unwatched: "Unwatched" };
  const markLabel = (watch, progress) => (watch === "partial" ? `Partly watched, ${progress.watched} of ${progress.total} episodes` : LABELS[watch]);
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

<!-- The round mark of a watch state: a green circle with a check (watched), a ring that fills
     with the part of the episodes watched (partial), or an empty ring (unwatched), dashed for
     a season that is not out yet. A click toggles Watched. -->
{#snippet mark(item, watch, progress, upcoming = false)}
  {@const share = progress ? progress.watched / progress.total : 0}
  <button
    class="mark {watch}"
    class:upcoming={upcoming && watch === "unwatched"}
    style:--share={`${Math.round(share * 360)}deg`}
    aria-pressed={watch === "watched"}
    aria-label={markLabel(watch, progress)}
    title={canToggle ? (watch === "watched" ? "Watched: click to mark it unwatched" : "Click to mark it watched") : markLabel(watch, progress)}
    disabled={!canToggle}
    onclick={() => ontoggle(item)}
  >
    {#if watch === "watched"}
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 8.3l2.3 2.3 4.7-4.9" /></svg>
    {/if}
  </button>
{/snippet}

<!-- Five stars of the rating of an item. A click on a star sets the rating; a click on the
     current rating removes it. -->
{#snippet stars(item, name)}
  {@const value = rating(item.text)}
  <div class="stars" role="group" aria-label={value ? `Rating of ${name}: ${value} of 5` : `Rate ${name}`}>
    {#each [1, 2, 3, 4, 5] as n}
      <button
        class="star"
        class:on={n <= value}
        aria-pressed={n === value}
        aria-label={`${n} of 5`}
        title={!canToggle ? `${value} of 5` : n === value ? "Click to remove the rating" : `Rate ${n} of 5`}
        disabled={!canToggle}
        onclick={() => onrate?.(item.id, n === value ? 0 : n)}
      >★</button>
    {/each}
  </div>
{/snippet}

{#snippet stateText(watch, progress)}
  <span class="state {watch}">{watch === "partial" ? `${progress.watched} of ${progress.total} episodes` : LABELS[watch]}</span>
{/snippet}

{#snippet progressBar(progress)}
  {#if progress && progress.watched > 0 && progress.watched < progress.total}
    <div class="progress" role="progressbar" aria-label="Episodes watched" aria-valuemin="0" aria-valuemax={progress.total} aria-valuenow={progress.watched}>
      <span style:width={`${(progress.watched / progress.total) * 100}%`}></span>
    </div>
  {/if}
{/snippet}

{#snippet seasonRow(season)}
  <div class="season">
    {@render mark(season.item, season.watch, season.progress, season.status === "Announced")}
    <strong>{season.title}</strong>
    {@render stateText(season.watch, season.progress)}
    {#if season.status}<span>{season.status}</span>{/if}
  </div>
  {@render progressBar(season.progress)}
  {#if season.detail}<p class="meta season-detail">{season.detail}</p>{/if}
{/snippet}

{#snippet card(entry)}
  {@const { item, title: name, kind, meta, seasons, notes, next } = entry}
  {@const cover = coverHash(item.text)}
  {@const rateable = kind === "card" || rating(item.text) > 0 || (kind === "movie" ? watchState(item) === "watched" : entry.finished || seasons.some(({ watch }) => watch !== "unwatched"))}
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
        <div class="season movie">{@render mark(item, watchState(item), null)}{@render stateText(watchState(item), null)}</div>
      {/if}
      {#if rateable && (canToggle || rating(item.text))}{@render stars(item, name)}{/if}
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
  .meta { color: var(--secondary-text); margin: 4px 0; white-space: pre-wrap; }
  .next { margin-top: 8px; }
  .season { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 10px; }
  .season span { color: var(--secondary-text); }
  .movie { margin-top: 8px; }
  .stars { display: flex; gap: 2px; margin-top: 6px; }
  .star { padding: 0 1px; background: none; font-size: 18px; line-height: 1; color: color-mix(in srgb, currentColor 25%, transparent); }
  .star.on { color: #c98a00; }
  .star:disabled { cursor: default; }
  .stars:has(.star:not(:disabled):hover) .star { color: #c98a00; }
  .star:not(:disabled):hover ~ .star { color: color-mix(in srgb, currentColor 25%, transparent); }
  .star:focus-visible { outline: 2px solid #c98a00; outline-offset: 1px; border-radius: 3px; }

  /* The watch marks. Green is the color of a done state; it reads on the light and the dark theme. */
  .mark {
    --watched: #2e9d55;
    flex: none;
    display: grid;
    place-items: center;
    box-sizing: border-box;
    width: 20px;
    height: 20px;
    padding: 0;
    border-radius: 50%;
    border: 2px solid color-mix(in srgb, currentColor 40%, transparent);
    background: none;
  }
  .mark:disabled { cursor: default; }
  .mark:not(:disabled):hover { border-color: var(--watched); }
  .mark:focus-visible { outline: 2px solid var(--watched); outline-offset: 2px; }
  .mark.upcoming { border-style: dashed; }
  .mark.watched { border-color: var(--watched); background: var(--watched); }
  .mark.watched svg { width: 14px; height: 14px; fill: none; stroke: #fff; stroke-width: 2.2; stroke-linecap: round; stroke-linejoin: round; }
  .mark.partial {
    border-color: var(--watched);
    background: conic-gradient(var(--watched) var(--share), transparent 0);
    background-clip: content-box;
    padding: 2px;
  }
  .season .state.watched { color: var(--watched, #2e9d55); font-weight: 600; }
  .season .state.partial { color: var(--text); font-weight: 600; }
  .progress {
    height: 4px;
    max-width: 240px;
    margin: 6px 0 2px 30px;
    border-radius: 2px;
    background: color-mix(in srgb, currentColor 14%, transparent);
    overflow: hidden;
  }
  .progress span { display: block; height: 100%; background: #2e9d55; }
  .season-row { padding: 7px 0; }
  .season-detail { margin-top: 0; }
  details { margin-top: 8px; }
  summary { cursor: pointer; color: var(--secondary-text); }
  .finished > summary { margin-bottom: 8px; }
  ul { padding-inline-start: 18px; white-space: pre-wrap; }
  .error { color: var(--blood-red, var(--text)); }
</style>
