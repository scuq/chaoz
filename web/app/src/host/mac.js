// The editor of the web client in the Mac app (F065, ADR-041): the page of the engine WebEditor
// of app/ChaozEditor. scripts/build-mac-editor.mjs builds it into one classic script. The page
// also shows the outline of the web client (OutlineView.svelte) in place of the editor (F068).
//
// - The page owns the text. Each change goes to the app as splices in UTF-16 units, the same as
//   TextSplice of the app, with the selection and the number of the open text (`gen`), so that
//   the app drops changes of a text that it already replaced.
// - Each function of `chaoz` returns a promise. The app waits for it, so that the protocol of the
//   editor (NoteEditor.swift) stays synchronous.
// - The keys that the owner of the editor can take (EditorKey) and the cursor at the top or the
//   bottom edge ask the app first, with a reply. If the app does not take them, the page does
//   the normal thing.

import { EditorSelection } from "@codemirror/state";
import { EditorView, runScopeHandlers } from "@codemirror/view";
import { cursorLineDown, cursorLineUp, insertNewlineAndIndent, redo, undo } from "@codemirror/commands";
import { createEditor, runCommand, continueList, fenceStarts, inCode, setImageAddress, find } from "../lib/editor.js";
import { runs } from "../lib/styler.js";
import { mount, unmount } from "svelte";
import OutlineView from "../OutlineView.svelte";
import { Outline } from "../lib/outline.js";
import { markdown, opml } from "../lib/export.js";
import { widthValues } from "../lib/settings.js";
import { setDoneNotesShown } from "../lib/donenote.js";
import { setFormatBarShown } from "../lib/formatbar.js";

const native = window.webkit?.messageHandlers?.chaoz;
const send = (message) => (native ? native.postMessage(message) : Promise.resolve(false));

let gen = 0;
let queue = [];
let posted = false;
// The keys that wait for the answer of the app.
let pending = Promise.resolve();

const view = () => editor.view;
const selection = () => {
  const s = view().state.selection.main;
  return { location: s.from, length: s.to - s.from };
};
/// The changes since the last state, and the selection.
const state = () => {
  const changes = queue;
  queue = [];
  return { gen, changes, sel: selection() };
};
/// Sends the state after the current task, once for all changes of the task.
function notify() {
  if (posted) return;
  posted = true;
  queueMicrotask(() => {
    posted = false;
    send({ type: "state", ...state() });
  });
}

// The left edge of the text, for the x of the cursor at an edge.
function textLeft(v) {
  const box = v.contentDOM.getBoundingClientRect();
  return box.left + parseFloat(getComputedStyle(v.contentDOM).paddingLeft || "0");
}

/// True if the cursor is on the first (or the last) line that shows.
function atEdge(v, bottom) {
  const s = v.state.selection.main;
  if (!s.empty) return false;
  const line = v.state.doc.lineAt(s.head);
  if (bottom ? line.number !== v.state.doc.lines : line.number !== 1) return false;
  const here = v.coordsAtPos(s.head);
  const end = v.coordsAtPos(bottom ? v.state.doc.length : 0);
  return !!here && !!end && Math.abs(here.top - end.top) < 2;
}

/// A key that the app can take: `test` says if it applies, `normal` is what the page does if
/// the app does not take it.
const owned = (message, test, normal) => (v) => {
  if (!test(v)) return false;
  const m = typeof message === "function" ? message(v) : message;
  const asked = send(m).then((taken) => {
    if (!taken) normal(v);
  });
  pending = pending.then(() => asked);
  return true;
};
const always = () => true;
const nothing = () => {};
const insert = (text) => (v) => v.dispatch(v.state.replaceSelection(text), { userEvent: "input.type", scrollIntoView: true });
const leave = (edge) => (v) => ({ type: "leave", edge, x: v.coordsAtPos(v.state.selection.main.head).left - textLeft(v) });
const keys = [
  { key: "Enter", run: owned({ type: "key", key: "returnKey" }, always, (v) => continueList(v) || insertNewlineAndIndent(v)) },
  { key: "Tab", run: owned({ type: "key", key: "tab" }, always, insert("\t")) },
  { key: "Shift-Tab", run: owned({ type: "key", key: "shiftTab" }, always, nothing) },
  { key: "Escape", run: owned({ type: "key", key: "escape" }, always, nothing) },
  { key: "Backspace", run: owned({ type: "key", key: "backspaceAtStart" }, (v) => v.state.selection.main.empty && v.state.selection.main.head === 0, nothing) },
  { key: "ArrowUp", run: owned(leave("top"), (v) => atEdge(v, false), cursorLineUp) },
  { key: "ArrowDown", run: owned(leave("bottom"), (v) => atEdge(v, true), cursorLineDown) },
];

// The bytes of an image come from the app over the scheme chaoz-att (WebEditor.swift). `version`
// changes when attachments arrive, so that an image that was missing loads again.
let version = 0;
setImageAddress((hash) => Promise.resolve(`chaoz-att://file/${hash}?v=${version}`));

/// The bytes in base64, for a message to the app.
function base64(bytes) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

async function attach(bytes, file) {
  const markdown = await send({ type: "attach", name: file?.name || "file", data: base64(bytes) });
  return markdown ? { markdown } : null;
}

const bridge = EditorView.updateListener.of((u) => {
  if (u.selectionSet && !u.docChanged) notify();
});

const editorBox = document.getElementById("editor");
const outlineBox = document.getElementById("outline");

const editor = createEditor({
  parent: editorBox,
  text: "",
  keys,
  label: "Note",
  title: true,
  extensions: [bridge],
  formatBar: true,
  // A link opens in the default browser of the Mac (F096): the page cannot navigate.
  openLink: (url) => send({ type: "open", url }),
  // A pasted or dropped file goes to the app, which keeps it and gives the Markdown for it.
  attach,
  onchange(changes) {
    queue.push(...changes);
    notify();
  },
});

/// The next frame, or 100 ms if the page gets no frames, as in a window that does not show.
let missed = 0;
const frame = () => new Promise((ok) => {
  const t = setTimeout(() => {
    missed++;
    ok();
  }, 100);
  requestAnimationFrame(() => {
    clearTimeout(t);
    ok();
  });
});

const KEYS = { returnKey: "Enter", backspace: "Backspace", tab: "Tab", shiftTab: "Tab", escape: "Escape", up: "ArrowUp", down: "ArrowDown" };
const NORMAL = { tab: insert("\t") };

// The outline (F068): the rows come from the store of the app, and each command goes to the app
// as its steps (outline_edit of the core), which gives the ids of the new items.
let outlineView = null;
// The model that the outline shows: its commands change it before the store has them.
let shown = null;
let look = { hide: false, reading: { fontSize: 16, lineHeight: 1.5, lineWidth: 72 }, readOnly: false, editing: true };

// The read mode: the app opens a note for reading (chaoz.setEditing), and the button Edit at the
// top right makes it editable. Done goes back to reading.
const modeButton = document.createElement("button");
modeButton.type = "button";
modeButton.className = "cz-mode";
modeButton.addEventListener("click", () => {
  setEditing(!look.editing);
  if (look.editing) (outlineView ?? editor).focus();
});
document.getElementById("app").append(modeButton);
function showMode() {
  modeButton.hidden = look.readOnly;
  modeButton.textContent = look.editing ? "Done" : "Edit";
  modeButton.classList.toggle("done", look.editing);
  modeButton.title = look.editing ? "Stop editing: the note is for reading" : "Edit the note";
  modeButton.setAttribute("aria-pressed", String(look.editing));
}
showMode();
function setEditing(on) {
  look.editing = !!on;
  editor.setEditing(look.editing);
  outlineView?.setReadMode(!look.editing);
  showMode();
}
async function outlineEdit(steps) {
  const r = await send({ type: "outlineEdit", steps: JSON.stringify(steps) });
  if (!r || r.error) throw new Error(r?.error ?? "the app did not answer");
  return r.ids;
}
const model = (json) => (shown = new Outline(JSON.parse(json), outlineEdit));
function closeOutline() {
  if (outlineView) unmount(outlineView);
  outlineView = null;
  shown = null;
  outlineBox.hidden = true;
  editorBox.hidden = false;
}

/// Shows the outline of the model in place of the editor. `focus` is true (the command mode on
/// the first item), "edit" (the first item in the edit), or `{ id, at, length }`: that item shows,
/// with the text from `at` to `at + length` selected.
function mountOutline(m, focus = true) {
  closeOutline();
  shown = m;
  editorBox.hidden = true;
  outlineBox.hidden = false;
  outlineView = mount(OutlineView, {
    target: outlineBox,
    props: {
      model: m,
      attach,
      hide: look.hide,
      reading: look.reading,
      readOnly: look.readOnly,
      readMode: !look.editing,
      focus,
      onchange: () => send({ type: "outlineChanged" }),
      onfail: (e) => send({ type: "outlineFailed", text: String(e?.message ?? e) }),
      reread: async () => {
        const json = await send({ type: "outlineRows" });
        if (json && outlineView) outlineView.reload(model(json));
      },
      onopen: (id) => send({ type: "openNote", id }),
      onmode: (mode) => send({ type: "outlineMode", ...mode }),
    },
  });
}

window.chaoz = {
  /// Shows the outline of the rows (JSON of outline_json) in place of the editor; with `item`,
  /// that item shows, with the text from `at` to `at + length` selected.
  async openOutline(json, item = null) {
    mountOutline(model(json), item ?? true);
    return state();
  },
  /// Convert to Outline (ADR-023): the lines of the note text after the first become items, or
  /// an empty first item comes. The outline shows. Gives the number of new items.
  async textToOutline(json) {
    const m = model(json);
    const made = m.linesToItems();
    if (!made.length) m.add("child", m.note);
    await m.idle();
    mountOutline(m, made.length ? true : "edit");
    return made.length;
  },
  /// Convert to Text (ADR-023): the items become list lines after the note text and go to the
  /// trash. The editor shows again. Gives the new text of the note.
  async outlineToText() {
    if (!shown) return null;
    const m = shown;
    const text = m.itemsToText();
    await m.idle();
    closeOutline();
    return text;
  },
  /// Export (F017): the note of the rows with its outline, as "md" or "opml".
  async exportNote(json, kind) {
    const m = new Outline(JSON.parse(json), async () => []);
    return kind === "opml" ? opml(m.noteText, m.note.children) : markdown(m.noteText, m.note.children);
  },
  async closeOutline() {
    closeOutline();
    return state();
  },
  /// A new copy of the outline from the store: the outline keeps its state.
  async reloadOutline(json) {
    // A change of this outline comes back from the store: no new copy.
    if (!outlineView || shown?.same(JSON.parse(json))) return;
    outlineView.reload(model(json));
  },
  /// A command of the menus: an editor command (bold, task, toggleDone) or a command of the
  /// outline by its name (outlinekeys.js).
  async outlineCommand(name) {
    if (!outlineView) return false;
    if (["task", "toggleDone", "doneNote", "bold", "italic", "code", "link", "strikethrough"].includes(name)) return !!outlineView.command(name);
    return !!outlineView.run(name);
  },
  /// The outline as indented lines, the mode, and the selection, for the tests.
  async outlineSnapshot() {
    return outlineView?.snapshot() ?? null;
  },
  async outlineTimes() {
    return outlineView?.takeTimes() ?? [];
  },
  async open(text, at, next) {
    gen = next;
    queue = [];
    editor.reset(text, at);
    return state();
  },
  async select(location, length) {
    const d = view().state.doc.length;
    const from = Math.min(location, d);
    view().dispatch({ selection: EditorSelection.single(from, Math.min(from + length, d)), scrollIntoView: true, userEvent: "select" });
    return state();
  },
  async perform(command) {
    const v = view();
    if (command === "undo") undo(v);
    else if (command === "redo") redo(v);
    else runCommand(v, command);
    return state();
  },
  /// Input as the user gives it (EditorInput): `{ type: "text" }` or `{ key: "returnKey" }`.
  async simulate(input) {
    const v = view();
    if (input.type != null) {
      for (const ch of input.type) insert(ch)(v);
    } else {
      const event = new KeyboardEvent("keydown", { key: KEYS[input.key], shiftKey: input.key === "shiftTab", bubbles: true, cancelable: true });
      if (!runScopeHandlers(v, event, "editor")) NORMAL[input.key]?.(v);
    }
    await pending;
    return state();
  },
  /// The measure of CodeMirror and the layout of the page now, and the next frame if the page
  /// shows. A page that does not show gets no frames: then this is the work before the frame,
  /// as `work` of measureKeys in the benchmarks of the web client.
  async flush() {
    const v = view();
    v.measure();
    v.coordsAtPos(v.state.selection.main.head);
    v.contentDOM.getBoundingClientRect();
    if (document.visibilityState === "visible") await frame();
    return { ...state(), missed, visible: document.visibilityState };
  },
  async isVisible(at) {
    const v = view();
    const c = v.coordsAtPos(Math.min(at, v.state.doc.length));
    if (!c) return false;
    const box = v.scrollDOM.getBoundingClientRect();
    return c.bottom > box.top && c.top < box.bottom;
  },
  /// The style names of the styler at `at`, as StyleName of the app.
  async styles(at) {
    const st = view().state;
    const line = st.doc.lineAt(Math.min(at, st.doc.length));
    const rel = at - line.from;
    return runs(line.text, inCode(st, line), fenceStarts(st).includes(line.from)).filter(([a, b]) => a <= rel && rel < b).map((r) => r[2]);
  },
  async placeCaret(edge, x) {
    const v = view();
    const d = v.state.doc;
    const at = v.coordsAtPos(edge === "top" ? 0 : d.length);
    const pos = at ? v.posAtCoords({ x: textLeft(v) + x, y: (at.top + at.bottom) / 2 }, false) : edge === "top" ? 0 : d.length;
    v.dispatch({ selection: { anchor: pos }, scrollIntoView: true, userEvent: "select" });
    return state();
  },
  async focus() {
    if (outlineView) outlineView.focus();
    else view().focus();
    return state();
  },
  /// Find in the note: "show", "next", "previous", or "close".
  async find(action) {
    if (outlineView) await outlineView.find(action);
    else find(view(), action);
    return state();
  },
  /// Attachments arrived: each image loads again.
  async refreshImages() {
    version++;
    dispatchEvent(new CustomEvent("chaoz-attachment", { detail: "*" }));
  },
  async setEditable(on) {
    editor.setReadOnly(!on);
    look.readOnly = !on;
    showMode();
  },
  /// The edit mode (true) or the read mode (false) of the note, for each text and outline that
  /// opens until the next call.
  async setEditing(on) {
    setEditing(on);
  },
  /// The colors and fonts (EditorTheme) and the reading settings as CSS values.
  async setLook(values, hide, reading) {
    for (const [k, v] of Object.entries(values)) document.documentElement.style.setProperty(k, v);
    // The margin and the width of the outline come from the line width, as in the web client.
    if (reading) for (const [k, v] of Object.entries(widthValues(reading.lineWidth))) document.documentElement.style.setProperty(k, v);
    // Show Done Notes (F091): the app keeps the setting.
    if (reading) setDoneNotesShown(!!reading.doneNotes, false);
    if (reading) setFormatBarShown(reading.formatBar !== false, false);
    editor.setHide(hide);
    look = { ...look, hide, reading: reading ?? look.reading };
    view().requestMeasure();
  },
};

send({ type: "ready" });
