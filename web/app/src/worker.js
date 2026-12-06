// The worker that holds the store (ADR-034). It loads the core as WebAssembly, makes OPFS the
// file system of SQLite, opens the store, and answers the calls of the page. The page thread
// never touches the store.
import init, * as core from "../core/pkg/chaoz_web_core.js";
import module from "../core/pkg/chaoz_web_core_bg.wasm?url";
import { title, preview } from "./lib/preview.js";

const DIRECTORY = ".chaoz";
const STORE = "notes.db";
// The list needs the title and two lines of each note, not a text of 100,000 words.
const HEAD = 2000;

const api = {
  notes({ filter = "all", tag = "", since = 0, limit = 500 }) {
    return core.notes(filter, tag, since, limit, HEAD).map((r) => ({ id: r.id, title: title(r.text), detail: preview(r.text), changed: r.changed }));
  },
  tags: () => core.tags(),
  text: (id) => core.text(id),
  create: (text) => core.create(text),
};

const started = performance.now();
try {
  await init({ module_or_path: module });
  const loaded = performance.now();
  await core.init(DIRECTORY);
  const pool = performance.now();
  core.open(STORE);
  postMessage({ ready: { version: core.version(), module_ms: loaded - started, files_ms: pool - loaded, open_ms: performance.now() - pool } });
} catch (e) {
  // A worker of a different page still holds the files of the store: the page tries again.
  const text = String(e);
  postMessage({ fatal: text, busy: /access handle|NoModificationAllowed|InvalidState/.test(text) });
}

onmessage = (e) => {
  const { id, method, args, stop } = e.data;
  if (stop) {
    // The page goes away: give the files of the store back. Safari keeps a page that the user
    // left, and a worker that lives on keeps the store closed for the next page (F046).
    core.close();
    // The page waits for this before the next tab opens the store.
    postMessage({ stopped: true });
    close();
    return;
  }
  try {
    postMessage({ id, result: api[method](...args) });
  } catch (err) {
    postMessage({ id, error: String(err) });
  }
};
