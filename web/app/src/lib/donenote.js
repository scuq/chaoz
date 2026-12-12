// Done notes (F091): a remark with the date on a done task, such as "done: 2026-12-12 14:03 —
// no IoC found". It is a line of the text, so it syncs, has versions, and an agent reads it.
//
// - In an outline, a done note is a line of the text of an item, after the first line.
// - In a text note, it is a line under a task line, indented 2 spaces more than the task.
// - The view hides each done note, unless Show Done Notes is on. A small mark after the task
//   tells that it has one, with the text as its tooltip. The line of the cursor always shows.

/// The start of a done note, after the indent.
const PREFIX = "done: ";
const DONE_LINE = /^(\s*)done: /;
const TASK_LINE = /^(\s*)(?:[-*+]|\d+[.)]) \[([ xX])\] /;

/// The date and time of a done note, in local time: 2026-12-12 14:03.
export function stamp(date = new Date()) {
  const p = (n) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${p(date.getMonth() + 1)}-${p(date.getDate())} ${p(date.getHours())}:${p(date.getMinutes())}`;
}

/// True if the line is a task or a done note: a right click there opens the menu of done notes.
export const isTaskOrDoneLine = (line) => TASK_LINE.test(line) || DONE_LINE.test(line);

/// True if the line is a done note.
export const isDoneLine = (line) => DONE_LINE.test(line);

/// The text of a done note line without the indent and the prefix.
export const doneText = (line) => line.replace(DONE_LINE, "");

// ---------- the global switch ----------

const KEY = "chaoz-done-notes";
let shown = (() => {
  try {
    return globalThis.localStorage?.getItem(KEY) === "1";
  } catch {
    return false;
  }
})();
const listeners = new Set();

/// True if the done notes show.
export const doneNotesShown = () => shown;

/// Shows or hides the done notes in each editor and outline. `keep` stores the choice in the
/// browser; the Mac app keeps it in its settings and passes false.
export function setDoneNotesShown(on, keep = true) {
  on = !!on;
  if (keep) {
    try {
      globalThis.localStorage?.setItem(KEY, on ? "1" : "0");
    } catch {
      // A page with no storage keeps the choice until it closes.
    }
  }
  if (on === shown) return;
  shown = on;
  for (const f of listeners) f(on);
}

/// Calls `f(on)` at each change of the switch. Gives the function that stops it.
export function onDoneNotes(f) {
  listeners.add(f);
  return () => listeners.delete(f);
}

// ---------- text notes ----------

/// The done notes of a text note: for each task line with done notes under it, the end of the
/// task line, the end of its last done note, and the texts. Lines are `text.split("\n")`.
export function doneBlocks(text) {
  const lines = text.split("\n");
  const out = [];
  let at = 0;
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const task = TASK_LINE.exec(line);
    const taskEnd = at + line.length;
    at += line.length + 1;
    if (!task) continue;
    let j = i + 1;
    let end = taskEnd;
    const notes = [];
    let pos = at;
    while (j < lines.length && isDoneLine(lines[j]) && DONE_LINE.exec(lines[j])[1].length > task[1].length) {
      notes.push(doneText(lines[j]));
      end = pos + lines[j].length;
      pos += lines[j].length + 1;
      j++;
    }
    if (notes.length) {
      out.push({ taskEnd, end, notes });
      at = pos;
      i = j - 1;
    }
  }
  return out;
}

/// The edit of the command Done with Note in a text note, with the cursor at `pos`: the task
/// line of the cursor becomes done (a plain line becomes a done task), and the cursor goes to
/// the end of a new done note under it, or of the last one it has. The edit is
/// { from, to, insert, anchor, head }, as in commands.js.
export function doneNoteEdit(text, pos, when = stamp()) {
  const start = text.lastIndexOf("\n", pos - 1) + 1;
  let end = text.indexOf("\n", pos);
  if (end < 0) end = text.length;
  let line = text.slice(start, end);
  // The cursor on a done note: its task is the line above it.
  let from = start;
  if (isDoneLine(line) && start > 0) {
    const s = text.lastIndexOf("\n", start - 2) + 1;
    if (TASK_LINE.test(text.slice(s, start - 1))) {
      from = s;
      end = start - 1;
      line = text.slice(s, end);
    }
  }
  const task = TASK_LINE.exec(line);
  let head;
  if (task) head = line.replace(/\[[ xX]\]/, (m) => (m === "[ ]" ? "[x]" : m));
  else {
    const indent = /^\s*/.exec(line)[0];
    const rest = line.slice(indent.length).replace(/^(?:[-*+]|\d+[.)]) /, "");
    head = `${indent}- [x] ${rest}`;
  }
  const indent = /^\s*/.exec(head)[0] + "  ";
  // The done notes under the task stay; the cursor goes to the end of the last one.
  const block = doneBlocks(text).find((b) => b.taskEnd === end);
  if (block) {
    const lastEnd = block.end + (head.length - line.length);
    return { from, to: end, insert: head, anchor: lastEnd, head: lastEnd };
  }
  const insert = `${head}\n${indent}${PREFIX}${when} — `;
  const caret = from + insert.length;
  return { from, to: end, insert, anchor: caret, head: caret };
}

// ---------- outline items ----------

/// The text of an item as its row shows it: the first line and the lines that are not done
/// notes, and the done notes apart.
export function splitItem(text) {
  const lines = text.split("\n");
  const shownLines = [lines[0]];
  const notes = [];
  for (const l of lines.slice(1)) (isDoneLine(l) ? notes : shownLines).push(isDoneLine(l) ? doneText(l) : l);
  return { text: shownLines.join("\n"), notes };
}

/// The text that the command Done with Note adds to an item, and the offset of the cursor
/// after it: a new done note at the end, or the end of the last done note it has.
export function itemDoneNote(text, when = stamp()) {
  const lines = text.split("\n");
  for (let i = lines.length - 1; i > 0; i--) {
    if (isDoneLine(lines[i])) return { add: "", at: lines.slice(0, i + 1).join("\n").length };
  }
  const add = `\n${PREFIX}${when} — `;
  return { add, at: text.length + add.length };
}
