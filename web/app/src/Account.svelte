<script>
  // The account of the user on the server and the state of the sync (F054), at the foot of the
  // sidebar.
  let { sync, problem = "", onsignin, onsignout, onsync, onsettings } = $props();

  /// One line that says where the notes of this device are.
  let line = $derived.by(() => {
    if (!sync.signedIn) return "The notes are on this device only.";
    if (sync.phase === "signin") return "The server does not know this device any more. Sign in again.";
    if (sync.phase === "syncing") {
      if (sync.of > 1) return `${sync.step === "send" ? "Sending" : "Getting"} note ${Math.min(sync.done + 1, sync.of)} of ${sync.of}`;
      return "Syncing";
    }
    if (sync.full) return "The storage on the server is full. New changes stay on this device.";
    if (sync.phase === "offline") return sync.pending ? "No connection. Changes wait on this device." : "No connection.";
    if (sync.phase === "error") return `The sync failed: ${sync.problem}`;
    if (sync.pending || sync.waiting.length) return "Changes wait on this device.";
    return "All notes are on the server.";
  });
</script>

<footer class="account" data-phase={sync.phase} data-pending={sync.pending}>
  {#if sync.signedIn}
    <strong>{sync.user || "Signed in"}</strong>
  {/if}
  <p role="status">{line}</p>
  {#if problem}
    <p class="problem" role="alert">{problem}</p>
  {/if}
  <div class="buttons">
    {#if !sync.signedIn || sync.phase === "signin"}
      <button onclick={onsignin}>Sign in</button>
    {/if}
    {#if sync.signedIn}
      {#if sync.phase !== "signin" && sync.phase !== "syncing"}
        <button onclick={onsync}>Sync now</button>
      {/if}
      <button onclick={onsignout}>Sign out</button>
    {/if}
    <button onclick={onsettings}>Settings</button>
  </div>
</footer>

<style>
  .account {
    margin-top: auto;
    padding: 14px 8px 4px;
    font-size: 12px;
  }

  strong {
    display: block;
    font-weight: 600;
    font-size: 13px;
  }

  p {
    margin: 2px 0 8px;
    color: var(--secondary-text);
    line-height: 1.35;
    overflow-wrap: anywhere;
  }

  .problem {
    color: var(--blood-red);
  }

  .buttons {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  button {
    padding: 5px 10px;
    border: 0;
    border-radius: 6px;
    background: var(--selected-row);
    cursor: pointer;
  }
</style>
