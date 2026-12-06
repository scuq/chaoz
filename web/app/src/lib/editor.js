// The editor of the web client (F053): CodeMirror 6 with the Markdown styler of the app.
//
// - Each line gets its styles from `styler.js` when the editor draws it, so the first frame has
//   the styles at each position of a long note. The only state of the styler is the list of the
//   fence lines, which follows each edit.
// - With `hide`, the Markdown characters outside the lines of the selection draw nothing
//   (ADR-014). The characters stay in the text.
// - An image of an attachment shows under its line.
// - Each change of the user goes to `onchange` as splices in UTF-16 units, as the core takes them.

import { Annotation, Compartment, EditorSelection, EditorState, StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, WidgetType, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { style, fences, inFence, isFence } from "./styler.js";
import { address } from "./files.js";
import "../editor.css";

/// A change that came from the store, not from the user: it is not saved again.
const fromStore = Annotation.define();

// The start offsets of the fence lines. A line is in a code block if an odd number of them
// comes before it.
const fenceField = StateField.define({
  create: (state) => fences(state.doc.toString()),
  update(starts, tr) {
    if (!tr.docChanged) return starts;
    let next = starts.map((p) => tr.changes.mapPos(p, 1));
    tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
      const first = tr.newDoc.lineAt(fromB);
      const last = tr.newDoc.lineAt(toB);
      next = next.filter((p) => p < first.from || p > last.to);
      for (let n = first.number; n <= last.number; n++) {
        const line = tr.newDoc.line(n);
        if (isFence(line.text)) next.push(line.from);
      }
    });
    return [...new Set(next)].sort((a, b) => a - b);
  },
});

const marks = new Map();
const mark = (name) => marks.get(name) || marks.set(name, Decoration.mark({ class: `cz-${name}` })).get(name);
const lines = new Map();
const lineOf = (name) => lines.get(name) || lines.set(name, Decoration.line({ class: `cz-line-${name}` })).get(name);
const hidden = Decoration.replace({});
// The styles that change the space or the font of the whole line.
const lineStyles = /^(heading[1-6]|codeBlock|fence|tableRow|tableRule)$/;

const hideCompartment = new Compartment();

function styled(view, hide) {
  const { doc, selection } = view.state;
  const starts = view.state.field(fenceField);
  const shownFrom = doc.lineAt(selection.main.from).from;
  const shownTo = doc.lineAt(selection.main.to).to;
  const out = [];
  const hides = [];
  for (const range of view.visibleRanges) {
    for (let pos = range.from; pos <= range.to; ) {
      const line = doc.lineAt(pos);
      const text = line.text;
      const quiet = hide && (line.to < shownFrom || line.from > shownTo);
      style(text, inFence(starts, line.from), (from, to, name) => {
        if (from === to) return;
        // A ">" of a quote stays: it is the only sign of the quote.
        if (quiet && name === "syntax" && text.charCodeAt(from) !== 62) {
          const range = hidden.range(line.from + from, line.from + to);
          out.push(range);
          hides.push(range);
          return;
        }
        out.push(mark(name).range(line.from + from, line.from + to));
        if (lineStyles.test(name)) out.push(lineOf(name).range(line.from));
      });
      pos = line.to + 1;
    }
  }
  return { decorations: Decoration.set(out, true), hides: Decoration.set(hides, true) };
}

const styler = (hide) =>
  ViewPlugin.fromClass(
    class {
      constructor(view) {
        Object.assign(this, styled(view, hide));
      }
      update(u) {
        const fencesChanged = u.startState.field(fenceField) !== u.state.field(fenceField);
        if (u.docChanged || u.viewportChanged || fencesChanged || (hide && u.selectionSet)) Object.assign(this, styled(u.view, hide));
      }
    },
    {
      decorations: (v) => v.decorations,
      // The cursor does not stop inside characters that draw nothing.
      provide: (p) => EditorView.atomicRanges.of((view) => view.plugin(p)?.hides || Decoration.none),
    },
  );

// Up and Down with hidden characters: the line that gets the cursor shows its characters, and
// the text moves to the right below the cursor. A second step puts the cursor back at its x, as
// the correction of ADR-014 does in the app.
let goal = null;
const vertical = (forward) => (view) => {
  const sel = view.state.selection.main;
  const at = view.coordsAtPos(sel.head);
  if (!at) return false;
  const x = goal && goal.view === view && goal.head === sel.head ? goal.x : at.left;
  const next = view.moveVertically(sel, forward);
  view.dispatch({ selection: EditorSelection.create([next]), scrollIntoView: true, userEvent: "select" });
  goal = { view, x, head: next.head };
  view.requestMeasure({
    read(v) {
      const c = v.coordsAtPos(v.state.selection.main.head);
      return c ? v.posAtCoords({ x, y: (c.top + c.bottom) / 2 }, false) : null;
    },
    write(pos, v) {
      if (pos === null || pos === v.state.selection.main.head) return;
      goal = { view, x, head: pos };
      // The editor refuses a change inside its measure step: right after it, before the frame.
      queueMicrotask(() => v.dispatch({ selection: { anchor: pos }, userEvent: "select" }));
    },
  });
  return true;
};
const verticalKeys = keymap.of([
  { key: "ArrowDown", run: vertical(true) },
  { key: "ArrowUp", run: vertical(false) },
]);

const hideExtensions = (hide) => (hide ? [styler(true), verticalKeys] : [styler(false)]);

// The image of an attachment, under the line that names it.
class ImageWidget extends WidgetType {
  constructor(hash) {
    super();
    this.hash = hash;
  }
  eq(other) {
    return other.hash === this.hash;
  }
  toDOM(view) {
    const box = document.createElement("div");
    box.className = "cz-image";
    const img = document.createElement("img");
    img.alt = "";
    // The height of the line changes when the image comes.
    img.onload = () => view.requestMeasure();
    address(this.hash).then(
      (src) => (img.src = src),
      () => box.classList.add("cz-image-missing"),
    );
    box.append(img);
    return box;
  }
}

const imageAddress = /!\[[^\]\n]*\]\(att:([0-9a-fA-F]{64})\)/g;

function imagesOf(doc, from, to) {
  const out = [];
  for (let n = doc.lineAt(from).number, last = doc.lineAt(to).number; n <= last; n++) {
    const line = doc.line(n);
    if (!line.text.includes("](att:")) continue;
    for (const m of line.text.matchAll(imageAddress)) {
      out.push(Decoration.widget({ widget: new ImageWidget(m[1].toLowerCase()), block: true, side: 1 }).range(line.to));
    }
  }
  return out;
}

const imageField = StateField.define({
  create: (state) => Decoration.set(imagesOf(state.doc, 0, state.doc.length)),
  update(images, tr) {
    if (!tr.docChanged) return images;
    images = images.map(tr.changes);
    tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
      const from = tr.newDoc.lineAt(fromB).from;
      const to = tr.newDoc.lineAt(toB).to;
      images = images.update({ filterFrom: from, filterTo: to, filter: () => false, add: imagesOf(tr.newDoc, from, to) });
    });
    return images;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/// Makes an editor in `parent`.
/// - `text`: the text of the note. `at`: the offset of the cursor, which the editor shows, with
///   `length` characters selected from there.
/// - `hide`: hide the Markdown characters outside the lines of the selection.
/// - `onchange(changes)`: the changes of the user, [{ at, delete, insert }], to apply in order.
/// - `attach(bytes)`: keeps a pasted or dropped file and gives { hash, mime }.
export function createEditor({ parent, text, at = 0, length = 0, hide = false, onchange = () => {}, attach = null }) {
  const listener = EditorView.updateListener.of((u) => {
    if (!u.docChanged || u.transactions.every((t) => t.annotation(fromStore))) return;
    const changes = [];
    u.changes.iterChanges((fromA, toA, fromB, toB, inserted) => changes.push({ at: fromB, delete: toA - fromA, insert: inserted.toString() }));
    onchange(changes);
  });

  /// Keeps the files and puts their addresses into the text at `pos`.
  async function insertFiles(view, files, pos) {
    for (const file of files) {
      const a = await attach(new Uint8Array(await file.arrayBuffer()));
      const name = (file.name || "file").replace(/[\[\]\n]/g, " ");
      const address = `${a.mime.startsWith("image/") ? "!" : ""}[${name}](att:${a.hash})`;
      const at = Math.min(pos, view.state.doc.length);
      view.dispatch({ changes: { from: at, insert: address }, selection: { anchor: at + address.length }, userEvent: "input.paste" });
      pos = at + address.length;
    }
  }
  const files = EditorView.domEventHandlers({
    paste(e, view) {
      const list = [...(e.clipboardData?.files || [])];
      if (!attach || !list.length) return false;
      e.preventDefault();
      insertFiles(view, list, view.state.selection.main.head);
      return true;
    },
    drop(e, view) {
      const list = [...(e.dataTransfer?.files || [])];
      if (!attach || !list.length) return false;
      e.preventDefault();
      insertFiles(view, list, view.posAtCoords({ x: e.clientX, y: e.clientY }) ?? view.state.selection.main.head);
      return true;
    },
  });

  const start = Math.min(at, text.length);
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc: text,
      // A match of a search is selected, so that the user sees it.
      selection: { anchor: start, head: Math.min(start + length, text.length) },
      extensions: [
        // The style element of the editor has the value that the policy of the page allows.
        EditorView.cspNonce.of(document.querySelector('meta[name="csp-nonce"]')?.content ?? ""),
        fenceField,
        imageField,
        history(),
        hideCompartment.of(hideExtensions(hide)),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": "Note", spellcheck: "true", autocapitalize: "sentences" }),
        files,
        listener,
      ],
    }),
    scrollTo: start ? EditorView.scrollIntoView(start, { y: "center" }) : undefined,
  });

  return {
    view,
    text: () => view.state.doc.toString(),
    focus: () => view.focus(),
    setHide: (on) => view.dispatch({ effects: hideCompartment.reconfigure(hideExtensions(on)) }),
    /// The store has a different text, from a different tab or device: show it.
    setText(next) {
      const now = view.state.doc.toString();
      if (next === now) return;
      // Only the part that differs changes, so that the cursor and the scroll position stay.
      let a = 0;
      while (a < now.length && a < next.length && now.charCodeAt(a) === next.charCodeAt(a)) a++;
      let b = 0;
      while (b < now.length - a && b < next.length - a && now.charCodeAt(now.length - 1 - b) === next.charCodeAt(next.length - 1 - b)) b++;
      view.dispatch({ changes: { from: a, to: now.length - b, insert: next.slice(a, next.length - b) }, annotations: fromStore.of(true) });
    },
    destroy: () => view.destroy(),
  };
}

/// For the benchmarks: measures each key of the user in this editor from now on. The result is
/// a function that gives and clears the samples { work, frame } in ms: the time from the key
/// event to the end of the update with its layout, and to the next frame.
export function measureKeys(view) {
  let keyAt = null;
  let samples = [];
  let waiting = null;
  view.contentDOM.addEventListener("keydown", (e) => (keyAt = e.timeStamp), true);
  const listener = EditorView.updateListener.of((u) => {
    if (keyAt === null || !(u.docChanged || u.selectionSet)) return;
    const start = keyAt;
    keyAt = null;
    const head = u.state.selection.main.head;
    // The layout that the frame needs, now, so that its time counts.
    u.view.contentDOM.getBoundingClientRect();
    queueMicrotask(() => {
      u.view.coordsAtPos(head);
      const work = performance.now() - start;
      requestAnimationFrame(() => {
        const c = new MessageChannel();
        c.port1.onmessage = () => {
          samples.push({ work, frame: performance.now() - start });
          waiting?.();
          waiting = null;
        };
        c.port2.postMessage(0);
      });
    });
  });
  view.dispatch({ effects: StateEffect.appendConfig.of(listener) });
  return {
    /// Resolves when the next key has its frame.
    next: () => new Promise((ok) => (waiting = ok)),
    take() {
      const s = samples;
      samples = [];
      return s;
    },
  };
}
