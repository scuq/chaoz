<script>
  // The window of the web client: the sidebar, the note list, and the note, as in the app.
  import { onMount } from "svelte";
  import { start, call, stop } from "./lib/store.js";
  import { allowed, guide } from "./lib/gate.js";
  import { saver } from "./lib/saver.js";
  import { measureKeys } from "./lib/editor.js";
  import { beginSignIn, finishSignIn, signInAnswer } from "./lib/account.js";
  import Account from "./Account.svelte";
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
  // The note in the editor: { id, text, at }. The text is that of the moment the note opened.
  let note = $state(null);
  // A different text of this note from a different tab.
  let remote = $state(null);
  let hide = $state(localStorage.getItem("chaoz-hide") === "1");
  let saved = $state("saved");
  let noteView = $state(null);
  // On a narrow screen one part shows at a time.
  let part = $state("list"); // sidebar, list, note
  const save = saver(call, (s) => (saved = s));
  // The state of the sync, from the worker.
  let sync = $state({ signedIn: false, user: "", phase: "off", step: "", done: 0, of: 0, pending: false, full: false, waiting: [], usage: null, last: 0, problem: "" });
  let accountProblem = $state("");

  async function signIn() {
    accountProblem = "";
    try {
      await beginSignIn();
    } catch (e) {
      accountProblem = `The sign-in did not start: ${e.message}`;
    }
  }

  async function signOut() {
    sync = await call("signOut", false);
  }


  async function refresh() {
    const midnight = new Date().setHours(0, 0, 0, 0);
    [rows, tags] = await Promise.all([call("notes", { ...entry, since: midnight }), call("tags")]);
    if (!rows.some((r) => r.id === selected)) await select(rows[0]?.id ?? null, false);
  }

  /// Opens a note in the editor, with the cursor at the offset `at`.
  async function select(id, show = true, at = 0) {
    selected = id;
    remote = null;
    note = id ? { id, text: await call("text", id), at, focus: show } : null;
    if (show && id) part = "note";
  }

  async function view(next) {
    entry = next;
    part = "list";
    await refresh();
  }

  /// A new note, with no title and no question (principle 2).
  async function create() {
    const id = await call("create", "");
    if (entry.filter !== "all") entry = { filter: "all", tag: "" };
    await refresh();
    await select(id);
  }

  // The list shows a change of the text soon, not at each key.
  let listTimer = 0;
  function listSoon() {
    clearTimeout(listTimer);
    listTimer = setTimeout(refresh, 400);
  }

  function edited(id, changes, text) {
    save.push(id, changes, text);
  }

  /// The store changed. A change of a different tab can be in the note of the editor.
  async function changed(mine) {
    if (phase !== "ready") return;
    if (mine) return listSoon();
    await refresh();
    if (note && selected === note.id) remote = { text: await call("text", note.id) };
  }

  function toggleHide() {
    hide = !hide;
    localStorage.setItem("chaoz-hide", hide ? "1" : "0");
  }

  /// Alt+N makes a note, and Alt+H hides or shows the Markdown characters. A browser keeps
  /// Cmd+N and Ctrl+N for itself.
  function keys(e) {
    if (!e.altKey || e.metaKey || e.ctrlKey || phase !== "ready") return;
    if (e.code === "KeyN") create();
    else if (e.code === "KeyH") toggleHide();
    else return;
    e.preventDefault();
  }

  /// The start (ADR-036): in a tab with no persistent storage the client opens no store, starts
  /// no worker, and keeps no files. It only tells the user how to install it.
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
    if (!(await allowed())) {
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
        change: changed,
        event: (m) => m.event === "sync" && (sync = m.state),
        role: (r) => (document.documentElement.dataset.role = r),
      });
      await refresh();
      sync = await call("syncState");
      phase = "ready";
      // The server sent the user back after the consent: the device gets its tokens.
      if (signInAnswer()) {
        try {
          const got = await finishSignIn();
          sync = await call("signIn", got.account, got.access);
        } catch (e) {
          accountProblem = `The sign-in failed: ${e.message}`;
        }
      }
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
    // The switch in the storage of the page: the address loses its query in a sign-in.
    if (new URLSearchParams(location.search).has("test") || localStorage.getItem("chaoz-test")) {
      window.chaoz = {
        call,
        refresh,
        rows: () => rows.map((r) => r.title),
        text: () => noteView?.text() ?? "",
        view: () => noteView?.view(),
        idle: () => save.idle(),
        select,
        sync: () => $state.snapshot(sync),
        measureKeys: () => measureKeys(noteView.view()),
        /// Opens a note at an offset: the time until the editor is there, and until its frame.
        async open(id, at = 0) {
          const t0 = performance.now();
          await select(id, true, at);
          await Promise.resolve();
          const made = performance.now() - t0;
          const frame = await new Promise((ok) =>
            requestAnimationFrame(() => {
              const c = new MessageChannel();
              c.port1.onmessage = () => ok(performance.now() - t0);
              c.port2.postMessage(0);
            }),
          );
          return { made, frame };
        },
      };
    }
    addEventListener("keydown", keys);
    const hide = () => stop();
    // A page that comes back from the page cache of the browser has no worker: load it again.
    const show = (e) => e.persisted && location.reload();
    addEventListener("pagehide", hide);
    addEventListener("pageshow", show);
    return () => {
      removeEventListener("pagehide", hide);
      removeEventListener("pageshow", show);
      removeEventListener("keydown", keys);
    };
  });
</script>

{#if phase === "ready"}
  <div class="window" data-part={part}>
    <Sidebar {entry} {tags} onselect={view}>
      <Account {sync} problem={accountProblem} onsignin={signIn} onsignout={signOut} onsync={() => call("syncNow")} />
    </Sidebar>
    <NoteList {rows} {selected} onselect={select} onmenu={() => (part = "sidebar")} oncreate={create} />
    <NoteView
      bind:this={noteView}
      {note}
      {remote}
      {hide}
      {saved}
      onedit={edited}
      attach={(bytes) => call("attach", bytes)}
      onhide={toggleHide}
      onback={() => (part = "list")}
    />
  </div>
{:else if phase === "refused"}
  <main class="message gate" data-refusals={refusals}>
    <h1>chaoz needs storage that stays</h1>
    <p>
      chaoz keeps all your notes on this device. In a tab, your browser gives this page no storage that stays, so the browser could delete the notes, and chaoz
      would download all of them again. Install chaoz as an app, and it starts.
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
