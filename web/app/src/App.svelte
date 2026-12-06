<script>
  // The window of the web client: the sidebar, the note list, and the note, as in the app.
  import { onMount } from "svelte";
  import { start, call, stop } from "./lib/store.js";
  import { persistent, guide } from "./lib/gate.js";
  import Sidebar from "./Sidebar.svelte";
  import NoteList from "./NoteList.svelte";
  import NoteView from "./NoteView.svelte";

  let phase = $state("starting"); // starting, refused, ready, busy, error
  const help = guide(navigator.userAgent, navigator.maxTouchPoints);
  let beginning = false;
  // How many times the browser refused, so that the page shows that Try again did its work.
  let refusals = $state(0);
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

  /// The start (ADR-035): with no persistent storage the client opens no store, starts no
  /// worker, and keeps no files. It only tells the user how to get persistent storage.
  async function begin() {
    // One start at a time: a second one would start a second worker, which finds the store busy.
    if (beginning) return;
    beginning = true;
    try {
      await open();
    } finally {
      beginning = false;
    }
  }

  async function open() {
    if (!(await persistent().catch(() => false))) {
      phase = "refused";
      refusals += 1;
      return;
    }
    phase = "starting";
    // The service worker keeps the files of the client, so that it starts with no network.
    if ("serviceWorker" in navigator && import.meta.env.PROD) navigator.serviceWorker.register("/app/sw.js", { scope: "/app/" });
    try {
      const times = await start({
        // A different tab changed the store.
        change: () => phase === "ready" && refresh(),
        role: (r) => (document.documentElement.dataset.role = r),
      });
      await refresh();
      phase = "ready";
      // The times of the start, for the tests and the benchmarks.
      document.documentElement.dataset.ready = JSON.stringify({ ...times, page_ms: performance.now() });
    } catch (e) {
      phase = e.busy ? "busy" : "error";
      problem = e.message;
    }
  }

  onMount(() => {
    begin();
    // The tests reach the store through the page.
    if (new URLSearchParams(location.search).has("test")) window.chaoz = { call, refresh, rows: () => rows.map((r) => r.title) };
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
{:else if phase === "refused"}
  <main class="message gate" data-refusals={refusals}>
    <h1>chaoz needs storage that stays</h1>
    <p>
      chaoz keeps all your notes on this device. Your browser did not give this page storage that stays, so the browser could delete the notes, and chaoz would
      download all of them again. chaoz does not start without it.
    </p>
    <h2>In {help.browser}</h2>
    <ol>
      {#each help.steps as step}
        <li>{step}</li>
      {/each}
    </ol>
    <button onclick={begin}>Try again</button>
    {#if refusals > 1}
      <p role="status">The browser still gives no storage that stays.</p>
    {/if}
  </main>
{:else if phase === "busy"}
  <main class="message">
    <h1>chaoz cannot open the notes</h1>
    <p>A different page of this browser keeps the notes open and does not give them back. Close the other tabs and windows of chaoz, then load this page again.</p>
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

  .message h2 {
    margin: 20px 0 6px;
    font-size: 15px;
    font-weight: 600;
  }

  .message ol {
    margin: 0;
    padding-left: 20px;
    font-size: 15px;
    line-height: 1.5;
  }

  .gate {
    max-width: 520px;
    margin-top: 12vh;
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
