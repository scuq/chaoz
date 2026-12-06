<script>
  // Share a note (F057, ADR-029), as the share window of the app: the owner adds users of the
  // server by name as readers or editors, changes a role, and removes a member. A member leaves
  // a note of a different user.
  import { onMount } from "svelte";

  let { note, title, call, onclose } = $props();
  let dialog = $state(null);
  let info = $state(null);
  let message = $state("Getting the members from the server…");
  let name = $state("");
  let role = $state("read");
  let leaving = $state(false);

  function summary(i) {
    if (i.role === "owner") return i.members.length ? "You share this note." : "Only you have this note. Add a user of the server by name.";
    return i.role === "write" ? `${i.owner} shares this note with you. You can edit it.` : `${i.owner} shares this note with you. You can read it.`;
  }

  async function run(f) {
    try {
      info = await f();
      message = summary(info);
    } catch (e) {
      message = `The server refused: ${e.message}`;
    }
  }

  async function add(e) {
    e.preventDefault();
    const who = name.trim();
    if (!who) return;
    await run(() => call("share", note, who, role));
    name = "";
  }

  async function leave() {
    try {
      await call("leave", note);
      onclose(true);
    } catch (e) {
      message = `The server refused: ${e.message}`;
    }
  }

  onMount(() => {
    dialog.showModal();
    run(() => call("shareInfo", note));
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={dialog} class="sheet share" aria-label="Share {title}" onclose={() => onclose(false)} onclick={(e) => e.target === dialog && dialog.close()}>
  <h2>Share {title}</h2>
  <p role="status">{message}</p>
  {#if info?.role === "owner"}
    {#if info.members.length}
      <ul>
        {#each info.members as m (m.name)}
          <li>
            <span class="who">{m.name}</span>
            <select aria-label="The role of {m.name}" value={m.role} onchange={(e) => run(() => call("share", note, m.name, e.currentTarget.value))}>
              <option value="read">Can read</option>
              <option value="write">Can edit</option>
            </select>
            <button onclick={() => run(() => call("unshare", note, m.name))}>Remove</button>
          </li>
        {/each}
      </ul>
    {/if}
    <form onsubmit={add}>
      <input aria-label="The name of a user" placeholder="Name of a user" autocomplete="off" spellcheck="false" bind:value={name} />
      <select aria-label="The role" bind:value={role}>
        <option value="read">Can read</option>
        <option value="write">Can edit</option>
      </select>
      <button>Share</button>
    </form>
  {:else if info}
    {#if leaving}
      <p>The note goes from this device. The owner keeps it.</p>
      <div class="row">
        <button onclick={leave}>Leave</button>
        <button onclick={() => (leaving = false)}>Cancel</button>
      </div>
    {:else}
      <button onclick={() => (leaving = true)}>Leave note</button>
    {/if}
  {/if}
  <div class="end"><button onclick={() => dialog.close()}>Close</button></div>
</dialog>

<style>
  ul {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
  }

  li,
  form,
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 6px 0;
  }

  .who {
    flex: 1;
    font-weight: 600;
  }

  input {
    flex: 1;
  }
</style>
