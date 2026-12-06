// Spike F047: CodeMirror 6 with Markdown styled while you type and with hidden Markdown
// characters, on a note of 100,000 words. The page gives `window.spike` to the test runner.
import { EditorState, EditorSelection, RangeSetBuilder } from "@codemirror/state";
import { EditorView, keymap, Decoration, ViewPlugin } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown } from "@codemirror/lang-markdown";
import { syntaxTree, syntaxTreeAvailable, ensureSyntaxTree, syntaxHighlighting, HighlightStyle } from "@codemirror/language";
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

// Up and Down with hidden characters: the line that gets the cursor shows its characters, and
// the text moves to the right below the cursor. A second step puts the cursor back at its x, as
// the correction of ADR-014 does in the app.
let goal = null;
const vertical = (forward) => (view) => {
  const sel = view.state.selection.main;
  const at = view.coordsAtPos(sel.head);
  if (!at) return false;
  const x = goal && goal.head === sel.head ? goal.x : at.left;
  const next = view.moveVertically(sel, forward);
  view.dispatch({ selection: EditorSelection.create([next]), scrollIntoView: true, userEvent: "select" });
  goal = { x, head: next.head };
  view.requestMeasure({
    read(v) {
      const c = v.coordsAtPos(v.state.selection.main.head);
      return c ? v.posAtCoords({ x, y: (c.top + c.bottom) / 2 }, false) : null;
    },
    write(pos, v) {
      if (pos === null || pos === v.state.selection.main.head) return;
      goal = { x, head: pos };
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

// The theme of the editor: a rule in the page loses against the default theme.
const theme = EditorView.theme({
  "&": { height: "100%" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "system-ui, sans-serif", fontSize: "16px", lineHeight: "1.5" },
  ".cm-content": { maxWidth: "720px", margin: "0 auto", padding: "24px 0", caretColor: "#fff" },
});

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
  /// `force` parses the text from its start to the screen before the first frame, so that the
  /// first frame has the styles.
  async open({ hide, at, force }) {
    view?.destroy();
    await frame();
    const t0 = performance.now();
    let parse = 0;
    let state = EditorState.create({
        doc: data.text,
        selection: { anchor: at },
        extensions: [
          theme,
          history(),
          hide ? verticalKeys : [],
          keymap.of([...defaultKeymap, ...historyKeymap]),
          EditorView.lineWrapping,
          markdown(),
          syntaxHighlighting(style),
          hide ? hideMarkdown : [],
          measure,
        ],
    });
    if (force) {
      // Past the target, for the lines of the screen below it.
      ensureSyntaxTree(state, Math.min(state.doc.length, at + 20_000), 10_000);
      parse = performance.now() - t0;
    }
    view = new EditorView({
      parent: document.getElementById("editor"),
      state,
      scrollTo: at ? EditorView.scrollIntoView(at, { y: "center" }) : undefined,
    });
    view.focus();
    const created = performance.now() - t0;
    const first = (await frame()) - t0;
    // The editor measures the lines and can correct the scroll position in a second frame.
    const second = (await frame()) - t0;
    // The parser works in slices when the thread is idle: the styles of the screen can come later.
    let styled = second;
    while (!syntaxTreeAvailable(view.state, view.viewport.to) && styled < 10_000) styled = (await frame()) - t0;
    const box = view.scrollDOM.getBoundingClientRect();
    const c = view.coordsAtPos(at);
    const { from, to } = view.viewport;
    return {
      created,
      parse,
      first,
      second,
      onScreen: !!c && c.top >= box.top && c.bottom <= box.bottom,
      styled,
      linesDrawn: view.state.doc.lineAt(to).number - view.state.doc.lineAt(from).number + 1,
    };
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
    // At the end of a row of the screen, the row can be shorter than the x of the cursor.
    const rowEnd = view.moveToLineBoundary(view.state.selection.main, true, true).head === head;
    return { length: view.state.doc.length, head, x: view.coordsAtPos(head)?.left, rowEnd };
  },
  text: () => view.state.doc.toString(),
  original: () => data.text,
  hiddenCount: () => view.plugin(hideMarkdown)?.decorations.size ?? 0,
  visibleText: () => view.contentDOM.innerText.slice(0, 300),
};

// With `auto` in the address, the page measures by itself and sends the result to the server:
// for a browser that no tool can control. It has no real key events. `insertText` goes through
// the text input of the browser, as a key does, and the time starts before the command.
if (new URLSearchParams(location.search).has("auto")) {
  const pct = (v, p) => [...v].sort((a, b) => a - b)[Math.round((v.length - 1) * p)];
  const type = async (at, n) => {
    await spike.cursor(at);
    for (let i = 0; i < n; i++) {
      const done = spike.armed();
      keyAt = performance.now();
      document.execCommand("insertText", false, "x");
      await done;
    }
    const s = spike.take();
    const work = s.map((x) => x.work);
    const fr = s.map((x) => x.frame);
    return { work_median: pct(work, 0.5), work_p99: pct(work, 0.99), work_max: pct(work, 1), frame_median: pct(fr, 0.5), frame_p99: pct(fr, 0.99), n: s.length };
  };
  (async () => {
    const info = spike.info();
    const r = { editor: true, agent: navigator.userAgent, info };
    try {
      const middle = Math.floor(info.chars / 2);
      const end = Math.floor(info.chars * 0.9);
      for (const hide of [false, true]) {
        const c = (r[hide ? "hide_on" : "hide_off"] = {});
        for (const [label, at, force] of [["open at the start", 0], ["open in the middle", middle], ["open at 90%", end], ["open in the middle, parse first", middle, true], ["open at 90%, parse first", end, true]]) {
          const runs = [];
          for (let i = 0; i < 7; i++) runs.push(await spike.open({ hide, at, force }));
          const f = (k) => pct(runs.slice(1).map((x) => x[k]), 0.5);
          c[label] = { parse: f("parse"), created: f("created"), first_frame: f("first"), first_frame_max: Math.max(...runs.slice(1).map((x) => x.first)), styled: f("styled"), onScreen: runs.every((x) => x.onScreen) };
        }
        await spike.open({ hide, at: info.normalAt + 100 });
        c.key_normal = await type(info.normalAt + 100, 300);
        c.key_long = await type(info.longAt + 6000, 300);
      }
    } catch (e) {
      r.error = String(e);
    }
    const { next } = await (await fetch("/result", { method: "POST", body: JSON.stringify(r) })).json();
    if (next) location.href = next;
  })();
}
