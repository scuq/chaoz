// Spike F047: CodeMirror 6 with Markdown styled while you type and with hidden Markdown
// characters, on a note of 100,000 words. The page gives `window.spike` to the test runner.
import { EditorState, RangeSetBuilder } from "@codemirror/state";
import { EditorView, keymap, Decoration, ViewPlugin } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { syntaxTree, syntaxTreeAvailable, syntaxHighlighting, HighlightStyle } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

// The same text on each run.
function random(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

/// A Markdown note: paragraphs of about 60 words with bold, italic, code, and links, a heading
/// before each tenth paragraph, and one paragraph of `long` words in the middle (ADR-006).
function note(words, long) {
  const r = random(9);
  const vocabulary = [];
  for (let i = 0; i < 5000; i++) {
    let w = "";
    for (let k = 3 + Math.floor(r() * 6); k > 0; k--) w += String.fromCharCode(97 + Math.floor(r() * 26));
    vocabulary.push(w);
  }
  const word = () => vocabulary[Math.floor(r() * r() * vocabulary.length)];
  const paragraph = (n) => {
    const out = [];
    for (let i = 0; i < n; i++) {
      const x = r();
      const w = word();
      if (x < 0.02) out.push(`**${w} ${word()}**`), i++;
      else if (x < 0.04) out.push(`*${w}*`);
      else if (x < 0.05) out.push("`" + w + "`");
      else if (x < 0.06) out.push(`[${w}](https://example.org/${word()})`);
      else out.push(w);
    }
    return out.join(" ");
  };
  let text = "";
  let n = 0;
  let k = 0;
  let longAt = -1;
  let normalAt = -1;
  while (n < words) {
    if (k % 10 === 0) text += `${"#".repeat(1 + (k / 10) % 3)} ${paragraph(4)}\n\n`;
    if (longAt < 0 && n >= words / 2) {
      longAt = text.length;
      text += paragraph(long) + "\n\n";
      n += long;
      normalAt = text.length;
    }
    text += paragraph(60) + "\n\n";
    n += 60;
    k++;
  }
  return { text, longAt, normalAt };
}

const style = HighlightStyle.define([
  { tag: t.heading1, fontSize: "1.8em", fontWeight: "700" },
  { tag: t.heading2, fontSize: "1.5em", fontWeight: "700" },
  { tag: t.heading3, fontSize: "1.25em", fontWeight: "700" },
  { tag: t.strong, fontWeight: "700", color: "#fff" },
  { tag: t.emphasis, fontStyle: "italic" },
  { tag: t.monospace, fontFamily: "ui-monospace, monospace", color: "#e0af68" },
  { tag: t.link, color: "#7aa2f7" },
  { tag: t.url, color: "#666" },
  { tag: t.processingInstruction, color: "#666" },
]);

// Hides the Markdown characters outside the lines of the selection (ADR-014). The characters
// stay in the text: a replace decoration draws nothing for them.
const hidden = Decoration.replace({});
const marks = new Set(["EmphasisMark", "HeaderMark", "CodeMark", "LinkMark"]);

function hiddenRanges(view) {
  const b = new RangeSetBuilder();
  const { doc, selection } = view.state;
  const from = doc.lineAt(selection.main.from).from;
  const to = doc.lineAt(selection.main.to).to;
  let last = -1;
  for (const range of view.visibleRanges) {
    syntaxTree(view.state).iterate({
      from: range.from,
      to: range.to,
      enter(n) {
        let hide = marks.has(n.name) || (n.name === "URL" && n.node.parent?.name === "Link");
        if (!hide || (n.to >= from && n.from <= to) || n.from < last) return;
        let end = n.to;
        // The space after the characters of a heading goes with them.
        if (n.name === "HeaderMark" && doc.sliceString(end, end + 1) === " ") end++;
        b.add(n.from, end, hidden);
        last = end;
      },
    });
  }
  return b.finish();
}

const hideMarkdown = ViewPlugin.fromClass(
  class {
    constructor(view) {
      this.decorations = hiddenRanges(view);
    }
    update(u) {
      if (u.docChanged || u.viewportChanged || u.selectionSet || syntaxTree(u.startState) !== syntaxTree(u.state))
        this.decorations = hiddenRanges(u.view);
    }
  },
  { decorations: (v) => v.decorations, provide: (p) => EditorView.atomicRanges.of((view) => view.plugin(p)?.decorations || Decoration.none) },
);

// After the browser made the next frame.
const frame = () =>
  new Promise((ok) =>
    requestAnimationFrame(() => {
      const c = new MessageChannel();
      c.port1.onmessage = () => ok(performance.now());
      c.port2.postMessage(0);
    }),
  );

let view = null;
let keyAt = null;
let samples = [];
let waiting = null;

// The time from the key event to the end of the update and its layout, and to the next frame.
addEventListener("keydown", (e) => (keyAt = e.timeStamp), true);
const measure = EditorView.updateListener.of((u) => {
  if (keyAt === null || !(u.docChanged || u.selectionSet)) return;
  const start = keyAt;
  keyAt = null;
  const head = u.state.selection.main.head;
  // The layout that the frame needs, now, so that its time counts.
  u.view.contentDOM.getBoundingClientRect();
  queueMicrotask(() => {
    u.view.coordsAtPos(head);
    const work = performance.now() - start;
    frame().then((at) => {
      samples.push({ work, frame: at - start });
      waiting?.();
      waiting = null;
    });
  });
});

const data = note(100_000, 2_000);

window.spike = {
  info: () => ({ chars: data.text.length, words: data.text.split(/\s+/).length, longAt: data.longAt, normalAt: data.normalAt }),

  /// Opens the note at an offset. `at` 0 is the start.
  async open({ hide, at }) {
    view?.destroy();
    await frame();
    const t0 = performance.now();
    view = new EditorView({
      parent: document.getElementById("editor"),
      state: EditorState.create({
        doc: data.text,
        selection: { anchor: at },
        extensions: [
          history(),
          keymap.of([...defaultKeymap, ...historyKeymap]),
          EditorView.lineWrapping,
          markdown(),
          syntaxHighlighting(style),
          hide ? hideMarkdown : [],
          measure,
        ],
      }),
      scrollTo: at ? EditorView.scrollIntoView(at, { y: "center" }) : undefined,
    });
    view.focus();
    const created = performance.now() - t0;
    const first = (await frame()) - t0;
    // The editor measures the lines and can correct the scroll position in a second frame.
    const second = (await frame()) - t0;
    const box = view.scrollDOM.getBoundingClientRect();
    const c = view.coordsAtPos(at);
    const { from, to } = view.viewport;
    return {
      created,
      first,
      second,
      onScreen: !!c && c.top >= box.top && c.bottom <= box.bottom,
      styled: syntaxTreeAvailable(view.state, to),
      linesDrawn: view.state.doc.lineAt(to).number - view.state.doc.lineAt(from).number + 1,
    };
  },

  /// The time until the syntax tree covers the end of the text.
  async parsed() {
    const t0 = performance.now();
    while (!syntaxTreeAvailable(view.state, view.state.doc.length)) await new Promise((r) => setTimeout(r, 20));
    return performance.now() - t0;
  },

  async cursor(pos) {
    view.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: "center" }) });
    await frame();
    await frame();
    samples = [];
  },

  /// Resolves when the update of the last key has its frame.
  settled: () => new Promise((ok) => (keyAt === null && !waiting ? frame().then(ok) : (waiting = ok))),
  armed() {
    return new Promise((ok) => (waiting = ok));
  },
  take() {
    const s = samples;
    samples = [];
    return s;
  },
  state() {
    const head = view.state.selection.main.head;
    return { length: view.state.doc.length, head, x: view.coordsAtPos(head)?.left, lineLength: view.state.doc.lineAt(head).length };
  },
  text: () => view.state.doc.toString(),
  original: () => data.text,
  hiddenCount: () => view.plugin(hideMarkdown)?.decorations.size ?? 0,
  visibleText: () => view.contentDOM.innerText.slice(0, 300),
};
