// The store of the page: calls to the worker that holds the core.

let worker = null;
let seq = 0;
const waiting = new Map();

/// Starts the worker and opens the store. Gives the times of the start. An error has `busy`
/// true if a different tab holds the store.
export function start() {
  worker = new Worker(new URL("../worker.js", import.meta.url), { type: "module" });
  return new Promise((ok, no) => {
    worker.onerror = (e) => no(new Error(e.message || "the worker of the store did not start"));
    worker.onmessage = (e) => {
      const m = e.data;
      if (m.ready) return ok(m.ready);
      if (m.fatal) return no(Object.assign(new Error(m.fatal), { busy: m.busy }));
      const w = waiting.get(m.id);
      waiting.delete(m.id);
      if (m.error) w.no(new Error(m.error));
      else w.ok(m.result);
    };
  });
}

/// Calls a method of the store in the worker.
export function call(method, ...args) {
  return new Promise((ok, no) => {
    const id = ++seq;
    waiting.set(id, { ok, no });
    worker.postMessage({ id, method, args });
  });
}

/// Closes the store and stops the worker.
export function stop() {
  worker?.postMessage({ stop: true });
  worker = null;
}
