// The worker that holds the store (ADR-034). It loads the core as WebAssembly, makes OPFS the
// file system of SQLite, opens the store, and answers the calls of the page. The page thread
// never touches the store.
import init, * as core from "../core/pkg/chaoz_web_core.js";
import module from "../core/pkg/chaoz_web_core_bg.wasm?url";
import { title, preview, imageHashes } from "./lib/preview.js";
import * as files from "./lib/files.js";
import * as sync from "./lib/sync.js";

const DIRECTORY = ".chaoz";
const STORE = "notes.db";
// The list needs the title and two lines of each note, not a text of 100,000 words.
const HEAD = 2000;

const toRow = (r) => ({ id: r.id, title: title(r.text), detail: preview(r.text), images: imageHashes(r.text), changed: r.changed, share: r.share ?? null, pinned: !!r.pinned, archived: !!r.archived });

const api = {
  notes({ filter = "all", tag = "", since = 0, limit = 500 }) {
    return core.notes(filter, tag, since, limit, HEAD).map(toRow);
  },
  /// The ids of the notes of a view, in order. The list asks for the rows near the screen.
  noteIds: ({ filter = "all", tag = "", since = 0, limit = 1_000_000 }) => core.note_ids(filter, tag, since, limit),
  rows: (ids) => core.rows(ids, HEAD).map(toRow),
  /// The notes that match a query, each with the text around the match and the place of the
  /// match in the text of the note. With `game`, only the game data notes of Game Builds.
  search: (query, limit = 100, game = false) => core.search(query, limit, HEAD, game).map((r) => ({ ...toRow(r), detail: r.snippet, at: r.position, length: r.length })),
  /// Keeps the bytes of a file as an attachment: the hash, the size, and the media type.
  async attach(bytes) {
    const a = core.attach(bytes);
    // The file first, then the answer: a page that has the hash can read the file.
    for (const [hash, data] of core.take_staged()) {
      try {
        await files.write(hash, data);
      } catch (e) {
        core.forget_attachment(hash);
        throw e;
      }
    }
    return a;
  },
  attachment: (hash) => core.attachment(hash),
  trash: (id) => core.trash(id),
  putBack: (id) => core.put_back(id),
  setPinned: (id, on) => core.set_pinned(id, on),
  setArchived: (id, on) => core.set_archived(id, on),
  /// The outline of a note (F058) as JSON: [id, parent, text, state], the note first.
  outline: (id) => core.outline(id),
  /// The steps of one command of the outline, in one batch. Gives the ids of the new items.
  outlineEdit(steps) {
    const ids = core.outline_edit(steps);
    rest();
    return ids;
  },
  /// The sign-in of the page, and the state of the sync for a tab that starts.
  signIn: (account, access) => sync.signIn(account, access),
  signOut: (removeNotes) => sync.signOut(removeNotes),
  syncNow: () => (sync.kick(0), sync.current()),
  syncState: () => sync.current(),
  /// The attachments of a note that the device does not have, also those over 16 MB that the
  /// sync left for the moment the user opens the note. Gives the hashes that came. The images of
  /// an inbox note of nyx24 come only with `captures`: Sync Images in Game Builds (F127).
  async getAttachments(note, captures = false) {
    const got = [];
    for (const hash of core.missing_attachments(note, captures)) if (await sync.attachment(note, hash).catch(() => false)) got.push(hash);
    return got;
  },
  readOnly: (id) => core.read_only(id),
  shareInfo: (note) => sync.shareInfo(note),
  share: (note, user, role) => sync.share(note, user, role),
  unshare: (note, user) => sync.unshare(note, user),
  leave: (note) => sync.leave(note),
  versions: (note) => sync.versions(note),
  version: (note, seq) => sync.version(note, seq),
  restore: (note, seq) => sync.restore(note, seq),
  saveVersion: (note) => sync.saveVersion(note),
  pdf: (note) => sync.pdf(note),
  server: () => sync.server(),
  endpoints: () => sync.endpoints(),
  createEndpoint: (spec) => sync.createEndpoint(spec),
  changeEndpoint: (id, change) => sync.changeEndpoint(id, change),
  deleteEndpoint: (id) => sync.deleteEndpoint(id),
  endpointToken: (id) => sync.endpointToken(id),
  dropEndpointToken: (id) => sync.dropEndpointToken(id),
  endpointLog: (id) => sync.endpointLog(id),
  /// One change of the editor: `del` UTF-16 units at `at` become `insert`.
  save(id, at, del, insert) {
    core.save(id, at, del, insert);
    rest();
  },
  /// The full text of a note. The same call twice changes the text once.
  setText(id, text) {
    core.set_text(id, text);
    rest();
  },
  tags: () => core.tags(),
  // The reminders of the open tasks (F106).
  reminders: () => core.reminders(),
  // Back up all notes (F079): the core writes the zip with the files of the attachments.
  async backup() {
    const hashes = [];
    const bytes = [];
    for (const h of core.backup_attachments()) {
      const b = await files.read(h);
      if (b) (hashes.push(h), bytes.push(b));
    }
    return core.backup(hashes, bytes, Date.now());
  },
  text: (id) => core.text(id),
  create: (text) => core.create(text),
};

const started = performance.now();
try {
  await init({ module_or_path: module });
  const loaded = performance.now();
  await core.init(DIRECTORY);
  core.known_attachments(await files.list());
  const pool = performance.now();
  core.open(STORE);
  // The sync starts after the store is open, so after the gate of the page (ADR-036).
  sync.start(core, (message) => postMessage(message));
  postMessage({ ready: { version: core.version(), module_ms: loaded - started, files_ms: pool - loaded, open_ms: performance.now() - pool } });
} catch (e) {
  // A worker of a different page still holds the files of the store: the page tries again.
  const text = String(e);
  postMessage({ fatal: text, busy: /access handle|NoModificationAllowed|InvalidState/.test(text) });
}

let queue = Promise.resolve();
// The calls that change the store on this device.
const LOCAL = new Set(["create", "attach", "save", "setText", "trash", "putBack", "setPinned", "setArchived", "outlineEdit"]);

// The index work of the core waits until the user pauses for two seconds (ADR-013).
let resting = 0;
function rest() {
  clearTimeout(resting);
  resting = setTimeout(() => (queue = queue.then(() => core.maintain()).catch(() => {})), 2000);
}

onmessage = (e) => {
  const { id, method, args, stop } = e.data;
  if (stop) {
    // The page goes away: give the files of the store back. Safari keeps a page that the user
    // left, and a worker that lives on keeps the store closed for the next page (F046).
    // After the calls that still run.
    queue = queue.then(async () => {
      // A sync that runs ends before its next request: it has the store.
      await sync.stop();
      core.close();
      // The page waits for this before the next tab opens the store.
      postMessage({ stopped: true });
      close();
    });
    return;
  }
  // One call at a time, in the order of the messages: a call that waits for a file must end
  // before the next call sees the store.
  queue = queue.then(async () => {
    try {
      postMessage({ id, result: await api[method](...args) });
      // A change of the user goes to the server soon.
      if (LOCAL.has(method)) sync.changed();
    } catch (err) {
      postMessage({ id, error: String(err) });
    }
  });
};
