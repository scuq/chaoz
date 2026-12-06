<script>
  // The text of one note, with the font and the line width of the editor of the app. It shows
  // the Markdown text as it is: the editor is a later feature.
  let { text, empty, onback } = $props();
</script>

<article class="note">
  <header>
    <button class="back" aria-label="Notes" onclick={onback}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
    </button>
  </header>
  {#if empty}
    <p class="none">No note selected</p>
  {:else}
    <div class="text" tabindex="-1">{text}</div>
  {/if}
</article>

<style>
  .note {
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--background);
  }

  header {
    height: 52px;
    flex: none;
    display: flex;
    align-items: center;
    padding: 0 10px;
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

  .text {
    flex: 1;
    overflow-y: auto;
    padding: 24px max(24px, calc((100% - 72ch) / 2)) 48px;
    font: 16px/1.4 var(--sans);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    outline: none;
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
