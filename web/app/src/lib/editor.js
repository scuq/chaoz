// The editor of the web client (F053): CodeMirror 6 with the Markdown styler of the app.
//
// - Each line gets its styles from `styler.js` when the editor draws it, so the first frame has
//   the styles at each position of a long note. The only state of the styler is the list of the
//   fence lines, which follows each edit.
// - With `hide`, the Markdown characters outside the lines of the selection draw nothing
//   (ADR-014). The characters stay in the text.
// - An image of an attachment shows under its line.
// - In the read mode (`editing` false) the text does not change, except by a click on the box of
//   a task. The Markdown is hidden on each line, an image shows without its address, and the
//   format bar and "+ Tag" do not show.
// - Each change of the user goes to `onchange` as splices in UTF-16 units, as the core takes them.

import { Annotation, Compartment, EditorSelection, EditorState, Facet, Prec, StateEffect, StateField } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, WidgetType, keymap } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, isolateHistory } from "@codemirror/commands";
import { search, openSearchPanel, closeSearchPanel, findNext, findPrevious } from "@codemirror/search";
import { style, fences, inFence, isFence, isRule, runs } from "./styler.js";
import { modeOf, tokens } from "./highlight.js";
import { isToc, headings, depths } from "./toc.js";
import { tagLineOf, addTag, removeTag, cleanTag } from "./tagline.js";
import { edit as commandEdit, newline } from "./commands.js";
import { address } from "./files.js";
import { doneBlocks, doneNotesShown, onDoneNotes } from "./donenote.js";
import { bareUrls, linkAt, markdownLinks, openable, pasteLink, pastedUrl, shortUrl } from "./links.js";
import { formatBarShown, onFormatBar } from "./formatbar.js";
import "../editor.css";

/// A change that came from the store, not from the user: it is not saved again.
const fromStore = Annotation.define();

// The start offsets of the fence lines, in pairs of an opening and a closing fence. A line is in
// a code block if an odd number of them comes before it. An edit of a line that is or was a
// fence pairs the fences again, because a ~~~ in a ``` block is text.
const fenceField = StateField.define({
  create: (state) => fences(state.doc.toString()),
  update(starts, tr) {
    if (!tr.docChanged) return starts;
    let again = false;
    tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
      if (again) return;
      const a = tr.startState.doc.lineAt(fromA).from;
      const b = tr.startState.doc.lineAt(toA).to;
      if (starts.some((p) => p >= a && p <= b)) again = true;
      const last = tr.newDoc.lineAt(toB).number;
      for (let n = tr.newDoc.lineAt(fromB).number; n <= last && !again; n++) if (isFence(tr.newDoc.line(n).text)) again = true;
    });
    return again ? fences(tr.newDoc.toString()) : starts.map((p) => tr.changes.mapPos(p, 1));
  },
});

// Indented code blocks: a line with four spaces or a tab at its start, after an empty line (it
// cannot continue a paragraph), and not under a list item, where the indentation continues the
// item. The lines of one block can have empty lines between them.
const indented = (t) => /^( {4}|\t)/.test(t) && t.trim() !== "";
const listItem = /^ {0,3}(?:[-*+]|\d{1,9}[.)])(?:\s|$)/;
const afterBlock = /^ {0,3}(?:#{1,6}(?:\s|$)|`{3,}|~{3,})/;

/// True if the line is in an indented code block. `known` keeps the answers of one pass over
/// the lines, by line number.
export function indentedCode(doc, line, starts, known = new Map()) {
  if (!indented(line.text) || inFence(starts, line.from)) return false;
  let n = line.number - 1;
  let empty = false;
  for (let steps = 0; n >= 1 && steps < 1000; steps++, n--) {
    if (known.has(n) && indented(doc.line(n).text)) return remember(known, line.number, known.get(n));
    const t = doc.line(n).text;
    if (t.trim() === "") empty = true;
    else if (indented(t) && !inFence(starts, doc.line(n).from)) empty = false;
    else break;
  }
  if (n < 1) return remember(known, line.number, true);
  const above = doc.line(n).text;
  return remember(known, line.number, (empty || afterBlock.test(above) || isRule(above)) && !listItem.test(above));
}

function remember(known, n, value) {
  known.set(n, value);
  return value;
}

/// True if the line is code: in a fenced or an indented code block, but not a fence.
export function inCode(state, line) {
  const starts = state.field(fenceField);
  return (inFence(starts, line.from) && !starts.includes(line.from)) || indentedCode(state.doc, line, starts);
}

const marks = new Map();
const mark = (name) => marks.get(name) || marks.set(name, Decoration.mark({ class: `cz-${name}` })).get(name);
const lines = new Map();
const lineOf = (name) => lines.get(name) || lines.set(name, Decoration.line({ class: `cz-line-${name}` })).get(name);
const hidden = Decoration.replace({});
// The styles that change the space or the font of the whole line.
const lineStyles = /^(heading[1-6]|codeBlock|fence|tableRow|tableRule|rule)$/;

const hideCompartment = new Compartment();
const readOnlyCompartment = new Compartment();

/// True in the read mode: the user reads the note until a click on Edit.
const readingFacet = Facet.define({ combine: (v) => v.some(Boolean) });
/// True for a note that the user can only read (a share with the role read).
const lockedFacet = Facet.define({ combine: (v) => v.some(Boolean) });
/// The selection that shows its Markdown: none in the read mode.
const openSelection = (state) => (state.facet(readingFacet) ? { from: -2, to: -2 } : state.selection.main);

// A task line: the indent, the list mark, and the box "[ ]" or "[x]" with the space after it.
const taskLine = /^(\s*)(?:[-*+]|\d{1,9}[.)]) \[([ xX])\] /;
// A bullet that is no task: the indent and the mark.
const bulletLine = /^(\s*)[-*+] (?!\[[ xX]\] )/;

/// Copies the text to the clipboard, also where the page has no clipboard API.
function copyText(text) {
  const old = () => {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.append(area);
    area.select();
    document.execCommand("copy");
    area.remove();
  };
  if (navigator.clipboard?.writeText) navigator.clipboard.writeText(text).catch(old);
  else old();
}

/// Changes the task on the line at `pos`: open to done, done to open. One step of undo.
function toggleTaskAt(view, pos) {
  // The read mode allows a tick: it is a click on a control, not typing.
  if (view.state.facet(lockedFacet)) return;
  const line = view.state.doc.lineAt(pos);
  const m = taskLine.exec(line.text);
  if (!m) return;
  const at = line.from + m[0].length - 3;
  view.dispatch({ changes: { from: at, to: at + 1, insert: m[2] === " " ? "x" : " " }, userEvent: "input.toggle", annotations: isolateHistory.of("full") });
}

// The box of a task with hidden Markdown (F067): a click changes the task in the text.
class TaskWidget extends WidgetType {
  constructor(done) {
    super();
    this.done = done;
  }
  eq(other) {
    return other.done === this.done;
  }
  toDOM(view) {
    const box = document.createElement("span");
    box.className = "cz-taskbox";
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = this.done;
    input.tabIndex = -1;
    input.setAttribute("aria-label", this.done ? "Done task" : "Open task");
    // The whole box, with the gap to the text, takes the click. The cursor stays where it is:
    // the line keeps its hidden characters.
    box.addEventListener("mousedown", (e) => e.preventDefault());
    box.addEventListener("click", (e) => {
      e.preventDefault();
      toggleTaskAt(view, view.posAtDOM(box));
    });
    box.append(input);
    return box;
  }
  ignoreEvent() {
    return true;
  }
}

// ---------- links (F096) ----------

/// Opens a web address: a new tab of the browser, or what a host gives (the Mac app opens the
/// default browser).
const linkOpener = Facet.define({ combine: (v) => v[0] ?? ((url) => window.open(url, "_blank", "noopener,noreferrer")) });

/// An address longer than this shows short where its line has no cursor.
const LONG_URL = 45;

/// Selects the address of the link at `pos`, so that the user edits it.
function editLinkAt(view, pos) {
  const line = view.state.doc.lineAt(pos);
  const l = linkAt(line.text, pos - line.from);
  if (!l || l.urlFrom === undefined) return;
  view.dispatch({ selection: { anchor: line.from + l.urlFrom, head: line.from + l.urlTo }, scrollIntoView: true });
  view.focus();
}

/// Opens the link at `pos` if it has a web address. True if it did.
function openLinkAt(view, pos) {
  const line = view.state.doc.lineAt(pos);
  const l = linkAt(line.text, pos - line.from);
  if (!l || !openable(l.url)) return false;
  view.state.facet(linkOpener)(l.url);
  return true;
}

// A small widget that takes its own clicks: the pencil of a link, "(…)", a short address.
class LinkPartWidget extends WidgetType {
  constructor(kind, url) {
    super();
    this.kind = kind;
    this.url = url;
  }
  eq(other) {
    return other.kind === this.kind && other.url === this.url;
  }
  toDOM(view) {
    const el = document.createElement("span");
    if (this.kind === "edit") {
      // The end "](address)" of a link with hidden Markdown: a pencil that shows the address.
      el.className = "cz-link-edit";
      el.textContent = "✎";
      el.title = `Edit the link: ${this.url}`;
      el.setAttribute("role", "button");
      el.setAttribute("aria-label", "Edit the link");
    } else if (this.kind === "fold") {
      // A long address of a link on the line of the cursor.
      el.className = "cz-link-fold";
      el.textContent = "(…)";
      el.title = `Edit the address: ${this.url}`;
    } else {
      // A long web address with no Markdown, where its line has no cursor.
      el.className = "cz-url";
      el.textContent = shortUrl(this.url, LONG_URL);
      el.title = this.url;
    }
    el.addEventListener("mousedown", (e) => e.preventDefault());
    el.addEventListener("click", (e) => {
      e.preventDefault();
      if (this.kind === "url") {
        if (!e.altKey && !e.shiftKey) view.state.facet(linkOpener)(this.url);
      } else editLinkAt(view, view.posAtDOM(el));
    });
    return el;
  }
  ignoreEvent() {
    return true;
  }
}

/// With hidden Markdown, a click on the text of a link opens it; with the Markdown shown, a
/// click with Cmd (Ctrl) does. A click with Shift or Option places the cursor as before.
const linkClicks = (hide) =>
  EditorView.domEventHandlers({
    mousedown(e, view) {
      if (e.button !== 0 || e.shiftKey || e.altKey) return false;
      if (!hide && !(e.metaKey || e.ctrlKey)) return false;
      const target = e.target instanceof Element ? e.target.closest(".cz-link, .cz-url") : null;
      if (!target || !view.contentDOM.contains(target)) return false;
      const pos = view.posAtCoords({ x: e.clientX, y: e.clientY }) ?? view.posAtDOM(target);
      if (!openLinkAt(view, pos)) return false;
      e.preventDefault();
      return true;
    },
  });

const urlMark = Decoration.mark({ class: "cz-url" });

// The mark of a bullet with hidden Markdown.
class BulletWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const dot = document.createElement("span");
    dot.className = "cz-bullet";
    dot.textContent = "•";
    return dot;
  }
}

// The opening fence of a code block with hidden Markdown: the language and a button that copies
// the code.
class FenceWidget extends WidgetType {
  constructor(lang) {
    super();
    this.lang = lang;
  }
  eq(other) {
    return other.lang === this.lang;
  }
  toDOM(view) {
    const bar = document.createElement("span");
    bar.className = "cz-fence-bar";
    const lang = document.createElement("span");
    lang.className = "cz-fence-lang";
    lang.textContent = this.lang;
    const copy = document.createElement("button");
    copy.className = "cz-fence-copy";
    copy.type = "button";
    copy.textContent = "Copy";
    copy.addEventListener("mousedown", (e) => e.preventDefault());
    copy.addEventListener("click", (e) => {
      e.preventDefault();
      const state = view.state;
      const open = state.doc.lineAt(view.posAtDOM(bar));
      const close = state.field(fenceField).find((p) => p > open.from);
      const from = Math.min(open.to + 1, state.doc.length);
      const to = close === undefined ? state.doc.length : Math.max(from, close - 1);
      copyText(state.sliceDoc(from, to));
      copy.textContent = "Copied";
      setTimeout(() => (copy.textContent = "Copy"), 1200);
    });
    bar.append(lang, copy);
    return bar;
  }
  ignoreEvent() {
    return true;
  }
}

const fenceOpen = Decoration.line({ class: "cz-line-fenceOpen" });
const fenceClose = Decoration.line({ class: "cz-line-fenceClose" });
const quietFence = Decoration.line({ class: "cz-line-quietFence" });

/// The colors of the code of the fenced block that opens at `open`, by the start of each line, for
/// the lines up to `upTo`. A block of more than 3,000 lines starts its colors at `from`.
function blockTokens(doc, open, from, upTo, close) {
  const out = new Map();
  const mode = modeOf(doc.lineAt(open).text.replace(/^\s*(`{3,}|~{3,})/, ""));
  if (!mode) return out;
  let first = doc.lineAt(open).number + 1;
  if (doc.lineAt(from).number - first > 3000) first = doc.lineAt(from).number;
  const last = Math.min(doc.lineAt(upTo).number, close === undefined ? doc.lines : doc.lineAt(close).number - 1);
  if (last < first) return out;
  const lines = [];
  for (let n = first; n <= last; n++) lines.push(doc.line(n));
  tokens(mode, lines.map((l) => l.text), (i, a, b, kind) => {
    const at = lines[i].from;
    if (!out.has(at)) out.set(at, []);
    out.get(at).push([a, b, kind]);
  });
  return out;
}

function styled(view, hide) {
  const { doc, selection } = view.state;
  const reading = view.state.facet(readingFacet);
  const starts = view.state.field(fenceField);
  const known = new Map();
  // The colors of the code of the blocks in sight, by the opening fence.
  const colors = new Map();
  const lastVisible = view.visibleRanges.length ? view.visibleRanges[view.visibleRanges.length - 1].to : 0;
  const shownFrom = doc.lineAt(selection.main.from).from;
  const shownTo = doc.lineAt(selection.main.to).to;
  const out = [];
  const hides = [];
  const hideRange = (from, to, widget) => {
    const range = (widget ? Decoration.replace({ widget }) : hidden).range(from, to);
    out.push(range);
    hides.push(range);
  };
  for (const range of view.visibleRanges) {
    for (let pos = range.from; pos <= range.to; ) {
      const line = doc.lineAt(pos);
      const text = line.text;
      pos = line.to + 1;
      const quiet = hide && (reading || line.to < shownFrom || line.from > shownTo);
      // A fence: the top or the bottom of the box of a code block. With hidden Markdown, a block
      // with no cursor in it shows no fences: the top shows the language and Copy.
      const k = starts.indexOf(line.from);
      if (k >= 0) {
        const opens = k % 2 === 0;
        out.push((opens ? fenceOpen : fenceClose).range(line.from));
        const blockFrom = opens ? line.from : starts[k - 1];
        const blockTo = opens ? (k + 1 < starts.length ? doc.lineAt(starts[k + 1]).to : doc.length) : line.to;
        if (hide && (reading || blockTo < shownFrom || blockFrom > shownTo)) {
          out.push(quietFence.range(line.from));
          if (opens) hideRange(line.from, line.to, new FenceWidget(text.replace(/^\s*(`{3,}|~{3,})/, "").trim()));
          else if (line.to > line.from) hideRange(line.from, line.to);
          continue;
        }
      }
      const fenced = inFence(starts, line.from) && k < 0;
      const code = fenced || indentedCode(doc, line, starts, known);
      if (fenced) {
        const at = starts.filter((p) => p < line.from).length - 1;
        const open = starts[at];
        if (!colors.has(open)) colors.set(open, blockTokens(doc, open, line.from, lastVisible, starts[at + 1]));
        for (const [a, b, kind] of colors.get(open).get(line.from) ?? []) out.push(mark(`tok-${kind}`).range(line.from + a, line.from + b));
      }
      // Links (F096): where the line has no cursor, the address of a link is a pencil, and a long
      // web address is short. On the line of the cursor a long address is "(…)", unless the
      // cursor is in it.
      const tails = new Set();
      // In the read mode an image shows without its Markdown, and a line with only images has
      // no height: the images show under it.
      const pictures = reading && !code && text.includes("](att:") ? [...text.matchAll(imageAddress)].map((m) => [m.index, m.index + m[0].length]) : [];
      const inPicture = (from, to) => pictures.some(([a, b]) => from >= a && to <= b);
      for (const [a, b] of pictures) hideRange(line.from + a, line.from + b);
      if (pictures.length && !text.replace(imageAddress, "").trim()) out.push(lineOf("imageOnly").range(line.from));
      if (hide && !code) {
        const sel = selection.main;
        for (const l of markdownLinks(text)) {
          if (inPicture(l.from, l.to)) continue;
          if (quiet && reading) {
            hideRange(line.from + l.textTo, line.from + l.to);
            tails.add(l.textTo);
          } else if (quiet) {
            hideRange(line.from + l.textTo, line.from + l.to, new LinkPartWidget("edit", l.url));
            tails.add(l.textTo);
          } else if (l.url.length > 24 && !(sel.to >= line.from + l.urlFrom && sel.from <= line.from + l.urlTo)) {
            hideRange(line.from + l.textTo + 1, line.from + l.to, new LinkPartWidget("fold", l.url));
          }
        }
        for (const u of bareUrls(text)) {
          if (quiet && u.url.length > LONG_URL) hideRange(line.from + u.from, line.from + u.to, new LinkPartWidget("url", u.url));
          else out.push(urlMark.range(line.from + u.from, line.from + u.to));
        }
      }
      if (quiet && !code && !isRule(text)) {
        const t = taskLine.exec(text);
        const b = t ? null : bulletLine.exec(text);
        if (t) hideRange(line.from + t[1].length, line.from + t[0].length, new TaskWidget(t[2] !== " "));
        else if (b) hideRange(line.from + b[1].length, line.from + b[1].length + 1, new BulletWidget());
      }
      style(text, code, (from, to, name) => {
        if (from === to) return;
        if (inPicture(from, to)) return;
        // The end of a link that a pencil replaces.
        if (name === "syntax" && tails.has(from)) return;
        // A ">" of a quote stays: it is the only sign of the quote.
        if (quiet && name === "syntax" && text.charCodeAt(from) !== 62) {
          hideRange(line.from + from, line.from + to);
          return;
        }
        out.push(mark(name).range(line.from + from, line.from + to));
        if (lineStyles.test(name)) out.push(lineOf(name).range(line.from));
      }, k >= 0);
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
        const modeChanged = u.startState.facet(readingFacet) !== u.state.facet(readingFacet);
        if (u.docChanged || u.viewportChanged || fencesChanged || modeChanged || (hide && u.selectionSet)) Object.assign(this, styled(u.view, hide));
      }
    },
    {
      decorations: (v) => v.decorations,
      // The cursor does not stop inside characters that draw nothing.
      provide: (p) => EditorView.atomicRanges.of((view) => view.plugin(p)?.hides || Decoration.none),
    },
  );

// ---------- the format bar (F096) ----------

const ICONS = {
  heading: "M5 5v14M14 5v14M5 12h9M18 10l2-1v10",
  task: "M5 5h14v14H5zM8.5 12l2.5 2.5 4.5-5",
  bulletList: "M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01",
  bold: "M7 5h6a3.5 3.5 0 010 7H7zM7 12h7a3.5 3.5 0 010 7H7z",
  italic: "M11 5h7M6 19h7M14.5 5l-5 14",
  strikethrough: "M5 12h14M16 7.5c-.6-1.5-2.2-2.5-4-2.5-2.5 0-4 1.3-4 3 0 1.4 1 2.3 3 3M8 16.5c.6 1.5 2.2 2.5 4 2.5 2.5 0 4-1.3 4-3",
  code: "M9 8l-4 4 4 4M15 8l4 4-4 4",
  link: "M10 14a4 4 0 006 .5l2.5-2.5a4 4 0 00-5.7-5.7L11.5 7.6M14 10a4 4 0 00-6-.5L5.5 12a4 4 0 005.7 5.7l1.3-1.3",
  quote: "M6 17h3l2-4V7H5v6h3zM14 17h3l2-4V7h-6v6h3z",
  table: "M4 5h16v14H4zM4 10h16M4 15h16M10 5v14",
  image: "M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15.5 9.5h.01",
};

/// The buttons of the bar: [command, title]. "heading" opens the levels.
const BAR = [
  ["heading", "Heading"],
  ["task", "Task"],
  ["bulletList", "List"],
  null,
  ["bold", "Bold"],
  ["italic", "Italic"],
  ["strikethrough", "Strikethrough"],
  ["code", "Code"],
  null,
  ["link", "Link"],
  ["quote", "Quote"],
  ["table", "Table"],
  ["image", "Image"],
];

function icon(path) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  const p = document.createElementNS(ns, "path");
  p.setAttribute("d", path);
  svg.append(p);
  return svg;
}

/// A small bar at the bottom of the note with the common Markdown commands, for a user who does
/// not know the keys. A button keeps the selection; the switch of View hides the bar.
const formatBarPlugin = (pickFiles) =>
  ViewPlugin.fromClass(
    class {
      constructor(view) {
        this.view = view;
        const bar = (this.bar = document.createElement("div"));
        bar.className = "cz-formatbar";
        bar.setAttribute("role", "toolbar");
        bar.setAttribute("aria-label", "Format");
        const levels = (this.levels = document.createElement("div"));
        levels.className = "cz-formatbar-levels";
        levels.hidden = true;
        for (const [n, t] of [["heading1", "Heading 1"], ["heading2", "Heading 2"], ["heading3", "Heading 3"], ["heading0", "Text"]]) {
          const b = document.createElement("button");
          b.type = "button";
          b.textContent = t;
          b.className = n;
          b.addEventListener("mousedown", (e) => e.preventDefault());
          b.addEventListener("click", () => {
            levels.hidden = true;
            this.run(n);
          });
          levels.append(b);
        }
        for (const item of BAR) {
          if (!item) {
            const gap = document.createElement("span");
            gap.className = "cz-formatbar-gap";
            bar.append(gap);
            continue;
          }
          const [name, title] = item;
          if (name === "image" && !pickFiles) continue;
          const b = document.createElement("button");
          b.type = "button";
          b.title = title;
          b.setAttribute("aria-label", title);
          b.dataset.command = name;
          b.append(icon(ICONS[name]));
          // The editor keeps the focus and the selection.
          b.addEventListener("mousedown", (e) => e.preventDefault());
          b.addEventListener("click", () => {
            if (name === "heading") levels.hidden = !levels.hidden;
            else if (name === "image") this.pick();
            else this.run(name);
          });
          bar.append(b);
        }
        bar.append(levels);
        view.dom.append(bar);
        this.stop = onFormatBar(() => this.show());
        this.show();
      }
      run(name) {
        runCommand(this.view, name);
        this.view.focus();
      }
      pick() {
        const input = document.createElement("input");
        input.type = "file";
        input.accept = "image/*";
        input.multiple = true;
        input.addEventListener("change", () => {
          if (input.files?.length) pickFiles(this.view, [...input.files]);
        });
        input.click();
      }
      show() {
        const on = formatBarShown() && !this.view.state.readOnly;
        this.bar.hidden = !on;
        this.view.dom.classList.toggle("cz-has-formatbar", on);
      }
      update(u) {
        if (u.startState.readOnly !== u.state.readOnly) this.show();
      }
      destroy() {
        this.stop();
        this.bar.remove();
        this.view.dom.classList.remove("cz-has-formatbar");
      }
    },
  );

/// The start offsets of the fence lines in the state, for a host that asks for the styles.
export const fenceStarts = (state) => state.field(fenceField);

// Up and Down with hidden characters: the line that gets the cursor shows its characters, and
// the text moves to the right below the cursor. A second step puts the cursor back at its x, as
// the correction of ADR-014 does in the app.
let goal = null;
const vertical = (forward) => (view) => {
  const sel = view.state.selection.main;
  // At the point where a line wraps, the cursor is at the end of the upper row or at the start of
  // the lower one: its side says which.
  const at = view.coordsAtPos(sel.head, sel.assoc < 0 ? -1 : 1);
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

// The first line of a note is its title (F072): larger and bold, unless it is a heading.
const titleDecoration = Decoration.line({ class: "cz-line-title" });
const titleOf = (state) => {
  const first = state.doc.line(1).text;
  return !first.trim() || /^ {0,3}#{1,6}(\s|$)/.test(first) ? Decoration.none : Decoration.set([titleDecoration.range(0)]);
};
const titleLine = StateField.define({
  create: titleOf,
  update: (d, tr) => (tr.docChanged ? titleOf(tr.state) : d),
  provide: (f) => EditorView.decorations.from(f),
});

// With hidden Markdown, a click on the line of a task left of the right edge of its box (the
// indent, or a little off the box) toggles the task and does not put the cursor on the line.
const taskMargin = EditorView.domEventHandlers({
  mousedown(e, view) {
    if (e.button !== 0 || e.shiftKey || e.metaKey || e.ctrlKey || e.altKey) return false;
    const box = e.target instanceof Element ? e.target.closest(".cm-line")?.querySelector(".cz-taskbox") : null;
    if (!box || e.clientX > box.getBoundingClientRect().right) return false;
    e.preventDefault();
    toggleTaskAt(view, view.posAtDOM(box));
    return true;
  },
});

const hideExtensions = (hide) => (hide ? [styler(true), verticalKeys, taskMargin, linkClicks(true)] : [styler(false), linkClicks(false)]);

// The address of the bytes of an attachment for an image: the files of the browser, or what a
// host gives (the Mac app, F066).
let imageSource = address;
/// Sets how an image gets the address of its bytes: `fn(hash)` gives a promise of an address,
/// which rejects if there is no file.
export function setImageAddress(fn) {
  imageSource = fn;
}

export const getImageAddress = (hash) => imageSource(hash);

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
    const show = () =>
      imageSource(this.hash).then(
        (src) => {
          img.src = src;
          box.classList.remove("cz-image-missing");
        },
        () => box.classList.add("cz-image-missing"),
      );
    show();
    // A file that comes later, for example a large one when the note opens (F057). The detail
    // "*" shows each image again.
    const came = (e) => (e.detail === this.hash || e.detail === "*" ? show() : !box.isConnected && removeEventListener("chaoz-attachment", came));
    addEventListener("chaoz-attachment", came);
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

/// Runs a command of the editor (commands.js) on the selection. False if it changes nothing.
export function runCommand(view, command) {
  if (view.state.readOnly) return false;
  const { from, to } = view.state.selection.main;
  const e = commandEdit(command, view.state.doc.toString(), from, to);
  if (!e) return false;
  // Each command is one step of undo, as in the app (ADR-006).
  view.dispatch({ changes: { from: e.from, to: e.to, insert: e.insert }, selection: { anchor: e.anchor, head: e.head }, scrollIntoView: true, userEvent: "input.format", annotations: isolateHistory.of("full") });
  view.focus();
  return true;
}

/// Find in the note: "show" opens the panel with the selection as the text to find, "next" and
/// "previous" go to the next match, "close" closes the panel.
export function find(view, action) {
  if (action === "next") return findNext(view);
  if (action === "previous") return findPrevious(view);
  if (action === "close") return closeSearchPanel(view);
  return openSearchPanel(view);
}

/// Return in a list or a quote continues it, as in the app. Else the normal Return.
export function continueList(view) {
  if (view.state.readOnly) return false;
  const { from, to } = view.state.selection.main;
  const e = newline(view.state.doc.toString(), from, to);
  if (!e) return false;
  view.dispatch({ changes: { from: e.from, to: e.to, insert: e.insert }, selection: { anchor: e.anchor }, scrollIntoView: true, userEvent: "input" });
  return true;
}

// The keys of the commands that the editor has as in a word processor. The other commands are
// keys of the page (App.svelte), with Alt, because a browser keeps keys such as Cmd+L.
const commandKeys = keymap.of([
  { key: "Enter", run: continueList },
  { key: "Mod-b", run: (v) => runCommand(v, "bold") },
  { key: "Mod-i", run: (v) => runCommand(v, "italic") },
  { key: "Mod-Enter", run: (v) => runCommand(v, "toggleDone") },
  // Done with Note (F091): the task is done, and the cursor goes into its done note.
  { key: "Mod-Shift-Enter", run: (v) => runCommand(v, "doneNote") },
]);

// Done notes (F091, donenote.js): the lines "done: ..." under a task hide behind a mark, unless
// Show Done Notes is on or the cursor is in them. They are block-sized changes of the layout,
// so they come from a state field.
const doneNotesEffect = StateEffect.define();
const doneShownField = StateField.define({
  create: () => doneNotesShown(),
  update(on, tr) {
    for (const e of tr.effects) if (e.is(doneNotesEffect)) on = e.value;
    return on;
  },
});

class DoneMarkWidget extends WidgetType {
  constructor(notes) {
    super();
    this.notes = notes;
  }
  eq(other) {
    return other.notes.join("\n") === this.notes.join("\n");
  }
  toDOM() {
    const s = document.createElement("span");
    s.className = "cz-done-mark";
    s.textContent = "✎";
    s.title = this.notes.join("\n");
    s.setAttribute("aria-label", `Done note: ${this.notes.join("; ")}`);
    return s;
  }
}

function doneDecorations(state) {
  const blocks = doneBlocks(state.doc.toString());
  if (!blocks.length) return Decoration.none;
  const on = state.field(doneShownField);
  const ranges = [];
  for (const b of blocks) {
    const inside = !state.facet(readingFacet) && state.selection.ranges.some((r) => r.to > b.taskEnd && r.from <= b.end);
    if (on || inside) {
      for (let pos = b.taskEnd + 1; pos <= b.end; ) {
        const line = state.doc.lineAt(pos);
        ranges.push(Decoration.line({ class: "cz-line-doneNote" }).range(line.from));
        pos = line.to + 1;
      }
    } else {
      ranges.push(Decoration.replace({ widget: new DoneMarkWidget(b.notes) }).range(b.taskEnd, b.end));
    }
  }
  return Decoration.set(ranges, true);
}

const doneField = StateField.define({
  create: doneDecorations,
  update(decos, tr) {
    if (tr.docChanged || tr.selection || tr.reconfigured || tr.effects.some((e) => e.is(doneNotesEffect))) return doneDecorations(tr.state);
    return decos;
  },
  provide: (f) => EditorView.decorations.from(f),
});

/// The switch of the page reaches each editor.
const doneSwitch = ViewPlugin.define((view) => {
  const off = onDoneNotes((on) => view.dispatch({ effects: doneNotesEffect.of(on) }));
  return { destroy: off };
});

// Tables (F025): the lines of a table draw as a table, except the table with the cursor, which
// shows its text. A table is a row, a rule such as |---|---|, and rows under it.
const rowLine = (text) => /^ {0,3}\|/.test(text);
const ruleLine = (text) => /^ {0,3}\|[\s|:-]*-[\s|:-]*$/.test(text);

/// The tables in the lines from `fromLine` to `toLine`, and in the lines next to them that are
/// rows: [{ from, to }] from the start of the first row to the end of the last.
function tablesIn(doc, fromLine, toLine, starts) {
  let first = fromLine;
  while (first > 1 && rowLine(doc.line(first - 1).text)) first--;
  let last = toLine;
  while (last < doc.lines && rowLine(doc.line(last + 1).text)) last++;
  const out = [];
  for (let n = first; n <= last; n++) {
    const line = doc.line(n);
    if (!rowLine(line.text) || inFence(starts, line.from)) continue;
    let end = n;
    while (end < doc.lines && rowLine(doc.line(end + 1).text)) end++;
    if (end > n && ruleLine(doc.line(n + 1).text) && !ruleLine(line.text)) out.push({ from: line.from, to: doc.line(end).to });
    n = end;
  }
  return out;
}

function allTables(state) {
  return state.doc.length && state.doc.toString().includes("|") ? tablesIn(state.doc, 1, state.doc.lines, state.field(fenceField)) : [];
}

const tableField = StateField.define({
  create: allTables,
  update(tables, tr) {
    if (!tr.docChanged) return tables;
    // A change of a fence line changes which lines are in a code block: look at all again.
    if (tr.startState.field(fenceField).length !== tr.state.field(fenceField).length) return allTables(tr.state);
    let next = tables.map((t) => ({ from: tr.changes.mapPos(t.from, 1), to: tr.changes.mapPos(t.to, -1) })).filter((t) => t.to > t.from);
    tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
      const a = tr.newDoc.lineAt(fromB).number;
      const b = tr.newDoc.lineAt(toB).number;
      const lo = tr.newDoc.line(Math.max(1, a - 1)).from;
      const hi = tr.newDoc.line(Math.min(tr.newDoc.lines, b + 1)).to;
      next = next.filter((t) => t.to < lo || t.from > hi);
      next.push(...tablesIn(tr.newDoc, Math.max(1, a - 1), Math.min(tr.newDoc.lines, b + 1), tr.state.field(fenceField)));
    });
    next.sort((x, y) => x.from - y.from);
    return next.filter((t, i) => i === 0 || t.from > next[i - 1].to);
  },
});

/// The cells of a row of a table, without the outer pipes. A pipe after a backslash or in code
/// is no border.
function cells(text) {
  const out = [];
  let start = text.indexOf("|") + 1;
  let code = false;
  for (let i = start; i < text.length; i++) {
    const c = text[i];
    if (c === "\\") i++;
    else if (c === "`") code = !code;
    else if (c === "|" && !code) {
      out.push(text.slice(start, i));
      start = i + 1;
    }
  }
  if (text.slice(start).trim()) out.push(text.slice(start));
  return out.map((c) => c.trim());
}

/// The text of a cell with the inline styles of the styler, and without its Markdown characters.
function cellNodes(text) {
  const list = runs(text);
  const box = document.createDocumentFragment();
  let i = 0;
  while (i < text.length) {
    const covering = list.filter(([a, b]) => a <= i && i < b);
    if (covering.some(([, , n]) => n === "syntax")) {
      i++;
      continue;
    }
    // The longest run of characters with the same styles.
    let j = i + 1;
    const names = covering.map(([, , n]) => n).join(" ");
    while (j < text.length) {
      const next = list.filter(([a, b]) => a <= j && j < b);
      if (next.some(([, , n]) => n === "syntax") || next.map(([, , n]) => n).join(" ") !== names) break;
      j++;
    }
    let node = document.createTextNode(text.slice(i, j));
    for (const n of names.split(" ").filter(Boolean)) {
      const span = document.createElement("span");
      span.className = `cz-${n}`;
      span.append(node);
      node = span;
    }
    box.append(node);
    i = j;
  }
  return box;
}

class TableWidget extends WidgetType {
  constructor(text, from) {
    super();
    this.text = text;
    this.from = from;
  }
  eq(other) {
    return other.text === this.text;
  }
  toDOM(view) {
    const lines = this.text.split("\n");
    const align = cells(lines[1]).map((c) => (c.startsWith(":") && c.endsWith(":") ? "center" : c.endsWith(":") ? "right" : "left"));
    const table = document.createElement("table");
    table.className = "cz-table";
    lines.forEach((line, k) => {
      if (k === 1) return;
      const tr = document.createElement("tr");
      cells(line).forEach((c, col) => {
        const cell = document.createElement(k === 0 ? "th" : "td");
        cell.style.textAlign = align[col] ?? "left";
        cell.append(cellNodes(c));
        tr.append(cell);
      });
      (k === 0 ? table.createTHead() : table.tBodies[0] ?? table.createTBody()).append(tr);
    });
    // A click puts the cursor in the first cell: the table shows its text.
    table.addEventListener("mousedown", (e) => {
      e.preventDefault();
      view.dispatch({ selection: { anchor: this.from + Math.min(2, lines[0].length) } });
      view.focus();
    });
    return table;
  }
  ignoreEvent() {
    return false;
  }
}

// The tables with no cursor in them draw as tables.
const tableDecorations = EditorView.decorations.compute([tableField, "selection", readingFacet], (state) => {
  const sel = openSelection(state);
  const out = [];
  for (const t of state.field(tableField)) {
    if (sel.to >= t.from && sel.from <= t.to) continue;
    out.push(Decoration.replace({ widget: new TableWidget(state.sliceDoc(t.from, t.to), t.from), block: true }).range(t.from, t.to));
  }
  return Decoration.set(out);
});

// The table of contents (F073): a line [[_TOC_]] outside the line of the cursor draws as a list
// of the headings of the note. A click on a heading moves the cursor to it. The list folds, and
// the choice stays for the next notes.
const noToc = { tocs: [], heads: [] };

function tocOf(state) {
  const doc = state.doc;
  const tocs = [];
  const texts = [];
  for (let n = 1; n <= doc.lines; n++) {
    const line = doc.line(n);
    texts.push(line.text);
    if (isToc(line.text) && !inCode(state, line)) tocs.push(line.from);
  }
  if (!tocs.length) return noToc;
  const heads = headings(texts, (n) => inCode(state, doc.line(n))).map((h) => ({ ...h, from: doc.line(h.line).from }));
  return { tocs, heads };
}

const tocField = StateField.define({
  create: tocOf,
  update(value, tr) {
    if (!tr.docChanged) return value;
    // A note with no table of contents looks only at the lines of the change, unless a fence
    // changed: then a [[_TOC_]] can come out of a code block.
    if (!value.tocs.length && tr.startState.field(fenceField).length === tr.state.field(fenceField).length) {
      let found = false;
      tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
        for (let n = tr.newDoc.lineAt(fromB).number; !found && n <= tr.newDoc.lineAt(toB).number; n++) found = isToc(tr.newDoc.line(n).text);
      });
      if (!found) return noToc;
    }
    return tocOf(tr.state);
  },
});

const tocKey = "chaoz-toc-folded";
let tocFolded = false;
try {
  tocFolded = globalThis.localStorage?.getItem(tocKey) === "1";
} catch {}
const foldToc = StateEffect.define();
const tocFold = StateField.define({
  create: () => tocFolded,
  update: (v, tr) => tr.effects.reduce((x, e) => (e.is(foldToc) ? e.value : x), v),
});

class TocWidget extends WidgetType {
  constructor(heads, folded, from) {
    super();
    this.heads = heads;
    this.folded = folded;
    this.from = from;
  }
  eq(other) {
    return other.folded === this.folded && other.heads.length === this.heads.length && other.heads.every((h, k) => h.text === this.heads[k].text && h.level === this.heads[k].level);
  }
  toDOM(view) {
    const nav = document.createElement("nav");
    nav.className = "cz-toc";
    nav.setAttribute("aria-label", "Contents");
    const head = document.createElement("div");
    head.className = "cz-toc-head";
    const fold = document.createElement("button");
    fold.type = "button";
    fold.className = "cz-toc-fold";
    fold.textContent = this.folded ? "▸" : "▾";
    fold.title = this.folded ? "Show the contents" : "Hide the contents";
    fold.setAttribute("aria-expanded", String(!this.folded));
    fold.addEventListener("mousedown", (e) => {
      e.preventDefault();
      e.stopPropagation();
      tocFolded = !this.folded;
      try {
        globalThis.localStorage?.setItem(tocKey, tocFolded ? "1" : "0");
      } catch {}
      view.dispatch({ effects: foldToc.of(tocFolded) });
    });
    const label = document.createElement("span");
    label.textContent = this.folded ? `Contents (${this.heads.length})` : "Contents";
    head.append(fold, label);
    nav.append(head);
    if (!this.folded) {
      const list = document.createElement("ul");
      if (!this.heads.length) {
        const li = document.createElement("li");
        li.className = "cz-toc-none";
        li.textContent = "No headings";
        list.append(li);
      }
      const depth = depths(this.heads);
      this.heads.forEach((h, k) => {
        const li = document.createElement("li");
        li.style.paddingLeft = `${depth[k] * 1.2}em`;
        const a = document.createElement("a");
        a.className = "cz-toc-link";
        a.append(cellNodes(h.text));
        a.addEventListener("mousedown", (e) => {
          e.preventDefault();
          e.stopPropagation();
          // The position of the heading now: the text can have changed since the list drew.
          const at = view.state.field(tocField).heads[k]?.from;
          if (at === undefined) return;
          view.dispatch({ selection: { anchor: at }, effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 24 }) });
          view.focus();
        });
        li.append(a);
        list.append(li);
      });
      nav.append(list);
    }
    // A click next to the links puts the cursor on the line: it shows its text.
    nav.addEventListener("mousedown", (e) => {
      e.preventDefault();
      view.dispatch({ selection: { anchor: this.from } });
      view.focus();
    });
    return nav;
  }
  ignoreEvent() {
    return false;
  }
}

const tocDecorations = EditorView.decorations.compute([tocField, tocFold, "selection", readingFacet], (state) => {
  const { tocs, heads } = state.field(tocField);
  if (!tocs.length) return Decoration.none;
  const sel = openSelection(state);
  const folded = state.field(tocFold);
  const out = [];
  for (const from of tocs) {
    const line = state.doc.lineAt(from);
    if (sel.to >= line.from && sel.from <= line.to) continue;
    out.push(Decoration.replace({ widget: new TocWidget(heads, folded, line.from), block: true }).range(line.from, line.to));
  }
  return Decoration.set(out);
});

// The tag line (F075): the second line of a note, when it has only #tags, draws as badges while
// the Markdown is hidden and the cursor is not on it. A note with no tag line gets the button
// "+ Tag" under its title. The buttons change the text, so undo and the sync work as for typing.
function headText(state) {
  const doc = state.doc;
  return doc.sliceString(0, doc.lines > 1 ? doc.line(2).to : doc.length);
}

function changeHead(view, change) {
  if (!change || view.state.readOnly) return;
  view.dispatch({ changes: { from: change.at, to: change.at + change.delete, insert: change.insert }, userEvent: "input" });
}

class TagBarWidget extends WidgetType {
  constructor(tags, line, readOnly) {
    super();
    this.tags = tags;
    this.line = line;
    this.readOnly = readOnly;
  }
  eq(other) {
    return other.line === this.line && other.readOnly === this.readOnly && other.tags.join(" ") === this.tags.join(" ");
  }
  toDOM(view) {
    const bar = document.createElement("div");
    bar.className = "cz-tagbar";
    if (!this.line) bar.classList.add("cz-tagbar-empty");
    for (const tag of this.tags) {
      const badge = document.createElement("span");
      badge.className = "cz-tagbadge";
      badge.textContent = `#${tag}`;
      if (!this.readOnly) {
        const x = document.createElement("button");
        x.type = "button";
        x.className = "cz-tagremove";
        x.textContent = "×";
        x.title = `Remove the tag #${tag}`;
        x.setAttribute("aria-label", x.title);
        x.addEventListener("mousedown", (e) => e.preventDefault());
        x.addEventListener("click", () => changeHead(view, removeTag(headText(view.state), tag)));
        badge.append(x);
      }
      bar.append(badge);
    }
    if (!this.readOnly) {
      const add = document.createElement("button");
      add.type = "button";
      add.className = "cz-tagadd";
      add.textContent = "+ Tag";
      add.title = "Add a tag to the note";
      add.addEventListener("mousedown", (e) => e.preventDefault());
      add.addEventListener("click", () => {
        const input = document.createElement("input");
        input.className = "cz-taginput";
        input.placeholder = "tag";
        input.setAttribute("aria-label", "New tag");
        input.spellcheck = false;
        let done = false;
        const close = () => {
          if (done) return;
          done = true;
          input.replaceWith(add);
        };
        input.addEventListener("keydown", (e) => {
          e.stopPropagation();
          if (e.key === "Escape") {
            e.preventDefault();
            close();
            view.focus();
          } else if (e.key === "Enter") {
            e.preventDefault();
            const tag = cleanTag(input.value);
            done = true;
            if (tag) changeHead(view, addTag(headText(view.state), tag));
            else input.replaceWith(add);
            view.focus();
          }
        });
        input.addEventListener("blur", close);
        add.replaceWith(input);
        input.focus();
      });
      bar.append(add);
    }
    // A click next to the badges puts the cursor on the tag line: it shows its text.
    bar.addEventListener("mousedown", (e) => {
      if (e.target !== bar || !this.line) return;
      e.preventDefault();
      view.dispatch({ selection: { anchor: tagLineOf(headText(view.state))?.to ?? 0 } });
      view.focus();
    });
    return bar;
  }
  ignoreEvent(e) {
    return e.target instanceof HTMLElement && /^(INPUT|BUTTON)$/.test(e.target.tagName);
  }
}

const tagBar = EditorView.decorations.compute(["doc", "selection", readingFacet], (state) => {
  const first = state.doc.line(1);
  if (!first.text.trim()) return Decoration.none;
  const line = tagLineOf(headText(state));
  const readOnly = state.readOnly;
  if (!line) {
    if (readOnly) return Decoration.none;
    return Decoration.set([Decoration.widget({ widget: new TagBarWidget([], false, false), block: true, side: 1 }).range(first.to)]);
  }
  const sel = openSelection(state);
  if (sel.to >= line.from && sel.from <= line.to) return Decoration.none;
  return Decoration.set([Decoration.replace({ widget: new TagBarWidget(line.tags, true, readOnly), block: true }).range(line.from, line.to)]);
});

/// Makes an editor in `parent`.
/// - `text`: the text of the note. `at`: the offset of the cursor, which the editor shows, with
///   `length` characters selected from there.
/// - `hide`: hide the Markdown characters outside the lines of the selection.
/// - `readOnly`: the user cannot change the text.
/// - `editing`: false for the read mode: the text changes only by a tick of a task, until
///   `setEditing(true)`.
/// - `onchange(changes)`: the changes of the user, [{ at, delete, insert }], to apply in order.
/// - `attach(bytes, file)`: keeps a pasted or dropped file and gives { hash, mime }, or
///   { markdown } with the text that refers to it, or null to refuse it.
/// - `keys`: key bindings of CodeMirror before all others, such as the keys of a row of the
///   outline (F058). `label`: the name of the text for a screen reader.
/// - `extensions`: more extensions of CodeMirror, for example the bridge of the Mac app (F065).
/// `title`: the first line shows as the title of the note (F072); not for the rows of an outline.
/// `formatBar`: the bar of the common commands at the bottom (F096). `openLink(url)`: opens a web
/// address; the default is a new tab of the browser.
export function createEditor({ parent, text, at = 0, length = 0, hide = false, readOnly = false, editing = true, onchange = () => {}, attach = null, keys = [], label = "Note", title = false, extensions = [], formatBar = false, openLink = null }) {
  const listener = EditorView.updateListener.of((u) => {
    if (!u.docChanged || u.transactions.every((t) => t.annotation(fromStore))) return;
    const changes = [];
    u.changes.iterChanges((fromA, toA, fromB, toB, inserted) => changes.push({ at: fromB, delete: toA - fromA, insert: inserted.toString() }));
    onchange(changes);
  });

  /// Keeps the files and puts their addresses into the text at `pos`.
  async function insertFiles(view, files, pos) {
    for (const file of files) {
      const a = await attach(new Uint8Array(await file.arrayBuffer()), file);
      if (!a) continue;
      const name = (file.name || "file").replace(/[\[\]\n]/g, " ");
      const address = a.markdown ?? `${a.mime.startsWith("image/") ? "!" : ""}[${name}](att:${a.hash})`;
      const at = Math.min(pos, view.state.doc.length);
      view.dispatch({ changes: { from: at, insert: address }, selection: { anchor: at + address.length }, userEvent: "input.paste" });
      pos = at + address.length;
    }
  }
  const files = EditorView.domEventHandlers({
    paste(e, view) {
      const list = [...(e.clipboardData?.files || [])];
      // A web address becomes a link with a short text, or the selected text as its text (F096).
      if (!list.length && !view.state.readOnly) {
        const url = pastedUrl(e.clipboardData?.getData("text/plain"));
        const sel = view.state.selection.main;
        const line = view.state.doc.lineAt(sel.from);
        const md = url && !inCode(view.state, line) && pasteLink(view.state.doc.sliceString(line.from, sel.from), view.state.sliceDoc(sel.from, sel.to), url);
        if (md) {
          e.preventDefault();
          view.dispatch({ changes: { from: sel.from, to: sel.to, insert: md }, selection: { anchor: sel.from + md.length }, userEvent: "input.paste", scrollIntoView: true });
          return true;
        }
      }
      if (!attach || !list.length || view.state.readOnly) return false;
      e.preventDefault();
      insertFiles(view, list, view.state.selection.main.head);
      return true;
    },
    drop(e, view) {
      const list = [...(e.dataTransfer?.files || [])];
      if (!attach || !list.length || view.state.readOnly) return false;
      e.preventDefault();
      insertFiles(view, list, view.posAtCoords({ x: e.clientX, y: e.clientY }) ?? view.state.selection.main.head);
      return true;
    },
  });

  // With hidden Markdown, a note with a title shows its tag line as badges (F075).
  const hideWith = (on) => [hideExtensions(on), on && title ? tagBar : []];
  // The settings now, so that `reset` makes a state with the same ones.
  let hidden = hide;
  let locked = readOnly;
  let writing = editing;
  // The read mode hides the Markdown on each line; a read-only note keeps the cursor and the
  // selection, so the user can copy.
  const modeWith = () => [
    EditorState.readOnly.of(locked || !writing),
    lockedFacet.of(locked),
    readingFacet.of(!writing),
    writing ? [] : [EditorView.editable.of(false), EditorView.editorAttributes.of({ class: "cz-reading" })],
  ];
  const all = () => [
    // The style element of the editor has the value that the policy of the page allows.
    EditorView.cspNonce.of(document.querySelector('meta[name="csp-nonce"]')?.content ?? ""),
    fenceField,
    title ? titleLine : [],
    imageField,
    tableField,
    tableDecorations,
    tocField,
    tocFold,
    tocDecorations,
    doneShownField,
    doneField,
    doneSwitch,
    history(),
    // Find in the note (F066): the panel opens with `find`, not with a key of its own. Escape in
    // the panel closes it, and the cursor goes back to the text (F085).
    search({ top: true }),
    keymap.of([{ key: "Escape", scope: "search-panel", run: (v) => (closeSearchPanel(v), v.focus(), true) }]),
    Prec.highest(keymap.of(keys)),
    commandKeys,
    hideCompartment.of(hideWith(hidden || !writing)),
    // A note that a different user shares read-only: the user reads, selects, and copies.
    readOnlyCompartment.of(modeWith()),
    keymap.of([...defaultKeymap, ...historyKeymap]),
    EditorView.lineWrapping,
    EditorView.contentAttributes.of({ "aria-label": label, spellcheck: "true", autocapitalize: "sentences" }),
    files,
    listener,
    openLink ? linkOpener.of(openLink) : [],
    formatBar ? formatBarPlugin(attach ? (view, picked) => insertFiles(view, picked, view.state.selection.main.head) : null) : [],
    ...extensions,
  ];
  const stateOf = (doc, from, to) => EditorState.create({ doc, selection: { anchor: from, head: to }, extensions: all() });

  const start = Math.min(at, text.length);
  const view = new EditorView({
    parent,
    // A match of a search is selected, so that the user sees it.
    state: stateOf(text, start, Math.min(start + length, text.length)),
    scrollTo: start ? EditorView.scrollIntoView(start, { y: "center" }) : undefined,
  });

  return {
    view,
    text: () => view.state.doc.toString(),
    focus: () => view.focus(),
    setHide(on) {
      hidden = on;
      view.dispatch({ effects: hideCompartment.reconfigure(hideWith(on || !writing)) });
    },
    setReadOnly(on) {
      locked = on;
      view.dispatch({ effects: readOnlyCompartment.reconfigure(modeWith()) });
    },
    /// The edit mode (true) or the read mode (false).
    setEditing(on) {
      if (writing === !!on) return;
      writing = !!on;
      view.dispatch({ effects: [readOnlyCompartment.reconfigure(modeWith()), hideCompartment.reconfigure(hideWith(hidden || !writing))] });
    },
    editing: () => writing,
    /// Shows a different text with the cursor at `at`, which is on the screen, and `length`
    /// characters selected. The history of undo starts again, and it is not a change.
    reset(next, at = 0, length = 0) {
      const from = Math.min(at, next.length);
      view.setState(stateOf(next, from, Math.min(from + length, next.length)));
      view.dispatch({ effects: EditorView.scrollIntoView(from, { y: from ? "center" : "start" }) });
    },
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
