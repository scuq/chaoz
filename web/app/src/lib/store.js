// The store of the page: calls to the worker that holds the core.
//
// One worker of the browser can hold the store (F046), so the tabs share it (F050):
// - The tab that holds the Web Lock is the owner. It runs the worker.
// - Each other tab sends its calls to the owner on a broadcast channel, and the owner passes
//   them to its worker. The page thread of the owner only passes messages: it does not touch
//   the store.
// - The owner gives the store up when its page goes away, and when its page hides while a
//   visible tab waits. The worker closes the store first, then the lock passes on. A call that
//   waits runs after the change.
// - After a call that changes the store, each tab hears of it.

const LOCK = "chaoz-store";
const me = crypto.randomUUID();
const channel = new BroadcastChannel(LOCK);
// The calls that change the store: each tab hears of them.
const WRITES = new Set(["create", "attach", "save", "setText", "trash", "restore", "leave", "outlineEdit"]);
// The changes that are not the same when they run twice. After a change of the owner such a
// call is not sent again, because the old owner may have done it.
const ONCE = new Set(["create", "attach", "save", "signIn", "trash", "share", "unshare", "leave", "restore", "saveVersion", "outlineEdit"]);
// A worker of a page that just went away can still hold the files for a moment.
const BUSY_TRIES = 30;
const BUSY_WAIT = 100;

let worker = null;
let owner = null; // the id of the tab that owns the store, or null while no tab does
let giveUp = null; // ends the hold of the lock, if this tab is the owner
let asking = null; // stops the request for the lock, if this tab waits for it
let times = null;
let seq = 0;
// id -> method: the calls of other tabs that the worker has not answered yet.
const relays = new Map();
let handlers = { change() {}, role() {}, event() {} };
let ready = null;
// id -> { ok, no, method, args, sent }: the calls of this tab with no answer yet.
const waiting = new Map();

const owns = () => owner === me;
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));

function startWorker() {
  return new Promise((ok, no) => {
    const w = new Worker(new URL("../worker.js", import.meta.url), { type: "module" });
    w.onerror = (e) => no(new Error(e.message || "the worker of the store did not start"));
    w.onmessage = (e) => {
      const m = e.data;
      if (m.ready) return ok([w, m.ready]);
      if (m.fatal) return no(Object.assign(new Error(m.fatal), { busy: m.busy }));
      if (m.stopped) return w.stopped?.();
      if (m.event) return heard(m);
      answer(m);
    };
  });
}

/// An answer of the worker: for a call of this tab, or of a different tab.
function answer(m) {
  if (typeof m.id === "string") {
    const [to, id] = m.id.split("/");
    const method = relays.get(m.id);
    relays.delete(m.id);
    channel.postMessage({ type: "answer", to, id: Number(id), result: m.result, error: m.error });
    if (!m.error && WRITES.has(method)) changed(to);
    return;
  }
  const method = waiting.get(m.id)?.method;
  settle(m);
  if (!m.error && WRITES.has(method)) changed(me);
}

function settle(m) {
  const w = waiting.get(m.id);
  if (!w) return;
  waiting.delete(m.id);
  if (m.error) return w.no(new Error(m.error));
  w.ok(m.result);
}

/// A message of the worker that is no answer: the state of the sync, or a change of the store
/// that the sync made. Each tab hears it.
function heard(m) {
  if (m.event === "store-changed") return changed("sync");
  channel.postMessage({ type: "event", event: m });
  handlers.event(m);
}

/// Tells each tab, this one too, that the tab `by` changed the store.
function changed(by) {
  channel.postMessage({ type: "changed", by });
  handlers.change(by === me);
}

/// Sends a call of this tab to the worker or to the owner. With no owner it waits.
function send(id) {
  const w = waiting.get(id);
  if (!owner) return;
  w.sent = true;
  if (owns()) worker.postMessage({ id, method: w.method, args: w.args });
  else channel.postMessage({ type: "call", to: owner, from: me, id, method: w.method, args: w.args });
}

/// After a change of the owner: the calls with no answer go to the new owner. A call that
/// changes the store and was sent before is not sent again, because the old owner may have done
/// it: it fails, and the caller decides.
function resend() {
  for (const [id, w] of waiting) {
    if (w.sent && ONCE.has(w.method)) {
      waiting.delete(id);
      w.no(new Error("the tab with the store went away during the change"));
    } else send(id);
  }
}

/// This tab holds the lock: it opens the store and owns it until `release`.
async function own() {
  let last;
  for (let i = 0; i < BUSY_TRIES; i++) {
    try {
      [worker, times] = await startWorker();
      break;
    } catch (e) {
      last = e;
      if (!e.busy) break;
      await sleep(BUSY_WAIT);
    }
  }
  if (!worker) {
    // The store does not open: this tab stops, and does not ask for the lock again.
    stopped = true;
    ready.no(last);
    return;
  }
  owner = me;
  channel.postMessage({ type: "owner", id: me, times });
  handlers.role("owner");
  ready.ok(times);
  resend();
  // A visible tab can wait while this tab is hidden.
  if (document.hidden) channel.postMessage({ type: "offer" });
  await new Promise((ok) => (giveUp = ok));
  giveUp = null;
  // Give the store up: no new calls, the answers of the last calls, then the store closes.
  owner = null;
  channel.postMessage({ type: "closing", id: me });
  handlers.role("waiting");
  for (let i = 0; relays.size > 0 && i < 100; i++) await sleep(10);
  await stopWorker();
}

function stopWorker() {
  const w = worker;
  worker = null;
  if (!w) return Promise.resolve();
  return new Promise((ok) => {
    w.stopped = ok;
    w.postMessage({ stop: true });
    // A worker that does not answer must not keep the lock.
    setTimeout(ok, 1000);
  });
}

/// Asks for the lock. The browser gives it to one tab at a time, in the order of the requests.
function ask() {
  if (asking || owns()) return;
  const stop = new AbortController();
  asking = stop;
  navigator.locks
    .request(LOCK, { signal: stop.signal }, async () => {
      asking = null;
      await own();
    })
    .catch(() => {})
    .finally(() => {
      if (asking === stop) asking = null;
      // The tab gave the store up and stays open: it waits for the store again.
      if (!stopped && !document.hidden) ask();
    });
}

let stopped = false;

channel.onmessage = (e) => {
  const m = e.data;
  switch (m.type) {
    case "who":
      if (owns()) channel.postMessage({ type: "owner", id: me, times });
      break;
    case "owner":
      if (m.id === me) break;
      owner = m.id;
      times = m.times;
      handlers.role("other");
      ready?.ok(m.times);
      resend();
      break;
    case "closing":
      if (owner === m.id) owner = null;
      break;
    case "call":
      if (m.to !== me || !worker) break;
      relays.set(`${m.from}/${m.id}`, m.method);
      worker.postMessage({ id: `${m.from}/${m.id}`, method: m.method, args: m.args });
      break;
    case "answer":
      if (m.to === me) settle(m);
      break;
    case "changed":
      handlers.change(m.by === me);
      break;
    case "event":
      handlers.event(m.event);
      break;
    case "offer":
      // The owner is hidden. A visible tab takes the store.
      if (!document.hidden && !owns()) channel.postMessage({ type: "want" });
      break;
    case "want":
      if (owns() && document.hidden) giveUp?.();
      break;
  }
};

function visibility() {
  if (stopped) return;
  if (document.hidden) {
    // A hidden tab does not wait for the store, so that a visible tab gets it first.
    if (owns()) channel.postMessage({ type: "offer" });
    else if (owner) asking?.abort();
  } else {
    ask();
    if (!owns()) channel.postMessage({ type: "want" });
  }
}

/// Opens the store for this tab: as the owner, or through the tab that owns it. Gives the times
/// of the start of the worker. `change(mine)` runs after each change of the store, with true
/// if this tab made it, `event(message)` for a message of the worker such as the state of the
/// sync, `role` with
/// "owner", "other", or "waiting" when the owner changes. An error has `busy` true if the files
/// of the store stay in use.
export function start(on = {}) {
  handlers = { ...handlers, ...on };
  stopped = false;
  ready = {};
  const promise = new Promise((ok, no) => Object.assign(ready, { ok, no }));
  document.addEventListener("visibilitychange", visibility);
  channel.postMessage({ type: "who" });
  ask();
  return promise;
}

/// Calls a method of the store.
export function call(method, ...args) {
  return new Promise((ok, no) => {
    const id = ++seq;
    waiting.set(id, { ok, no, method, args, sent: false });
    send(id);
  });
}

/// The page goes away: the store closes, and the lock passes on.
export function stop() {
  stopped = true;
  document.removeEventListener("visibilitychange", visibility);
  asking?.abort();
  if (owns()) {
    owner = null;
    channel.postMessage({ type: "closing", id: me });
    worker?.postMessage({ stop: true });
    worker = null;
    giveUp?.();
  }
}

export const role = () => (owns() ? "owner" : owner ? "other" : "waiting");
