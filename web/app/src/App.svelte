<script>
  // The window of the web client: the sidebar, the note list, and the note, as in the app.
  import { onMount } from "svelte";
  import { start, call, stop } from "./lib/store.js";
  import Sidebar from "./Sidebar.svelte";
  import NoteList from "./NoteList.svelte";
  import NoteView from "./NoteView.svelte";

  let phase = $state("starting"); // starting, ready, busy, error
  let problem = $state("");
  let entry = $state({ filter: "all", tag: "" });
  let tags = $state([]);
  let rows = $state([]);
  let selected = $state(null);
  let text = $state("");
  // On a narrow screen one part shows at a time.
  let part = $state("list"); // sidebar, list, note

  async function refresh() {
    const midnight = new Date().setHours(0, 0, 0, 0);
    [rows, tags] = await Promise.all([call("notes", { ...entry, since: midnight }), call("tags")]);
    if (!rows.some((r) => r.id === selected)) await select(rows[0]?.id ?? null, false);
  }

  async function select(id, show = true) {
    selected = id;
    text = id ? await call("text", id) : "";
    if (show && id) part = "note";
  }

  async function view(next) {
    entry = next;
    part = "list";
    await refresh();
  }

  onMount(() => {
    start()
      .then(async (times) => {
        await refresh();
        phase = "ready";
        // The times of the start, for the tests and the benchmarks.
        document.documentElement.dataset.ready = JSON.stringify({ ...times, page_ms: performance.now() });
      })
      .catch((e) => {
        phase = e.busy ? "busy" : "error";
        problem = e.message;
      });
    // The tests reach the store through the page.
    if (new URLSearchParams(location.search).has("test")) window.chaoz = { call, refresh };
    const hide = () => stop();
    // A page that comes back from the page cache of the browser has no worker: load it again.
    const show = (e) => e.persisted && location.reload();
    addEventListener("pagehide", hide);
    addEventListener("pageshow", show);
    return () => {
      removeEventListener("pagehide", hide);
      removeEventListener("pageshow", show);
    };
  });
</script>

{#if phase === "ready"}
  <div class="window" data-part={part}>
    <Sidebar {entry} {tags} onselect={view} />
    <NoteList {rows} {selected} onselect={select} onmenu={() => (part = "sidebar")} />
    <NoteView {text} empty={!selected} onback={() => (part = "list")} />
  </div>
{:else if phase === "busy"}
  <main class="message">
    <h1>chaoz is open in a different tab</h1>
    <p>One tab or window of this browser can use the notes at a time. Close the other one, then load this page again.</p>
    <button onclick={() => location.reload()}>Load again</button>
  </main>
{:else if phase === "error"}
  <main class="message">
    <h1>chaoz cannot open the notes</h1>
    <p>{problem}</p>
    <button onclick={() => location.reload()}>Load again</button>
  </main>
{/if}

<style>
  .window {
    display: grid;
    grid-template-columns: 220px 310px 1fr;
    height: 100%;
  }

  .message {
    max-width: 420px;
    margin: 20vh auto 0;
    padding: 0 24px;
  }

  .message h1 {
    font-size: 20px;
    font-weight: 600;
  }

  .message p {
    color: var(--secondary-text);
    font-size: 15px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  .message button {
    margin-top: 12px;
    padding: 8px 16px;
    border: 0;
    border-radius: 6px;
    background: var(--selected-row);
    cursor: pointer;
  }

  @media (max-width: 860px) {
    .window {
      grid-template-columns: 1fr;
    }

    .window > :global(*) {
      display: none;
    }

    .window[data-part="sidebar"] > :global(.sidebar),
    .window[data-part="list"] > :global(.list),
    .window[data-part="note"] > :global(.note) {
      display: flex;
    }
  }
</style>
