// The commands of the editor as text edits (F056), for both clients: the Mac app shows the same
// editor (ADR-041). Positions are in UTF-16 units, as in a JavaScript string.
//
// An edit is { from, to, insert, anchor, head }: the text from `from` to `to` becomes `insert`,
// and the selection after it goes from `anchor` to `head`.

import { doneNoteEdit } from "./donenote.js";

/// The edit of the command for the text and the selection, or null if the command does not
/// change the text. `command` is bold, italic, code, strikethrough, link, heading1 to heading6,
/// heading0 (normal text), task, toggleDone, doneNote (F091), quote, bulletList, or table.
export function edit(command, text, from, to) {
  switch (command) {
    case "doneNote":
      return doneNoteEdit(text, to);
    case "bold":
      return wrap("**", text, from, to);
    case "italic":
      return wrap("*", text, from, to);
    case "code":
      return wrap("`", text, from, to);
    case "strikethrough":
      return wrap("~~", text, from, to);
    case "link":
      return link(text, from, to);
    case "task":
      return lines(text, from, to, task);
    case "toggleDone":
      return lines(text, from, to, toggleDone);
    case "quote":
      return lines(text, from, to, quote);
    case "bulletList":
      return lines(text, from, to, bullet);
    case "table":
      return table(text, from, to);
  }
  const level = /^heading([0-6])$/.exec(command);
  if (level) return lines(text, from, to, (l) => heading(l, Number(level[1])));
  return null;
}

/// Puts the marks around the selection, or takes them away if they are already there.
function wrap(m, s, from, to) {
  const ml = m.length;
  const inner = s.slice(from, to);
  if (from >= ml && to + ml <= s.length && s.slice(from - ml, from) === m && s.slice(to, to + ml) === m) {
    return { from: from - ml, to: to + ml, insert: inner, anchor: from - ml, head: to - ml };
  }
  if (inner.length >= 2 * ml && inner.startsWith(m) && inner.endsWith(m)) {
    return { from, to, insert: inner.slice(ml, inner.length - ml), anchor: from, head: to - 2 * ml };
  }
  return { from, to, insert: m + inner + m, anchor: from + ml, head: to + ml };
}

/// The start and the end of the lines of a range, with the line end of the last line.
function lineRange(s, from, to) {
  const start = s.lastIndexOf("\n", from - 1) + 1;
  // A range that ends at the start of a line does not take that line, as NSString.lineRange.
  const last = to > from && s[to - 1] === "\n" ? to - 1 : to;
  const nl = s.indexOf("\n", last);
  return { start, end: nl < 0 ? s.length : nl + 1 };
}

/// A table of two columns: on the line of the cursor if it is empty, else under it after an
/// empty line. The first header cell is selected, to type over it.
function table(s, from, to) {
  const t = "| Column | Column |\n|---|---|\n|  |  |\n";
  const at = Math.min(to, s.length);
  const { start, end } = lineRange(s, at, at);
  const line = s.slice(start, end);
  if (!line.trim()) return { from: start, to: end, insert: t, anchor: start + 2, head: start + 8 };
  const prefix = line.endsWith("\n") ? "\n" : "\n\n";
  const where = end + prefix.length + 2;
  return { from: end, to: end, insert: prefix + t, anchor: where, head: where + 6 };
}

/// "[selection]()" with the cursor between the parentheses, or "[]()" with it in the brackets.
function link(s, from, to) {
  const inner = s.slice(from, to);
  const cursor = inner ? to + 3 : from + 1;
  return { from, to, insert: `[${inner}]()`, anchor: cursor, head: cursor };
}

/// Changes each line of the selection. One line keeps the cursor in its text.
function lines(s, from, to, change) {
  const { start, end } = lineRange(s, from, to);
  const text = s.slice(start, end);
  const newline = text.endsWith("\n");
  const parts = (newline ? text.slice(0, -1) : text).split("\n");
  const next = parts.map(change).join("\n") + (newline ? "\n" : "");
  if (next === text) return null;
  if (parts.length === 1) {
    const delta = next.length - text.length;
    const a = Math.max(start, from + delta);
    return { from: start, to: end, insert: next, anchor: a, head: a + (to - from) };
  }
  return { from: start, to: end, insert: next, anchor: start, head: start + next.length - (newline ? 1 : 0) };
}

function split(line) {
  const i = line.search(/[^ ]/);
  return i < 0 ? [line, ""] : [line.slice(0, i), line.slice(i)];
}

function heading(line, n) {
  const level = /^#*/.exec(line)[0].length;
  let rest = line;
  let old = 0;
  if (level >= 1 && level <= 6 && (line.length === level || line[level] === " ")) {
    old = level;
    rest = line.slice(level).replace(/^ +/, "");
  }
  if (n <= 0 || n > 6 || n === old) return rest;
  return "#".repeat(n) + " " + rest;
}

/// The list mark at the start of a line after its indentation: "- ", "* ", "+ ", "1. ", or
/// "1) ", and the task box after it. { mark, number, task, length } or null. `task` is " " for an
/// open task, "x" for a done task, and null for no task.
function listMark(rest) {
  let m;
  if ("-*+".includes(rest[0] ?? "x") && rest[1] === " ") {
    m = { mark: `${rest[0]} `, number: null, task: null, length: 2 };
  } else {
    const d = /^(\d{1,9})([.)]) /.exec(rest);
    if (!d) return null;
    m = { mark: `${d[1]}${d[2]} `, number: Number(d[1]), task: null, length: d[1].length + 2 };
  }
  const box = rest.slice(m.length, m.length + 4);
  if (box.length === 4 && box[0] === "[" && box[2] === "]" && box[3] === " " && " xX".includes(box[1])) {
    m.task = box[1] === " " ? " " : "x";
    m.length += 4;
  }
  return m;
}

/// Makes the line a task with its own list mark, or a task a normal line again.
function task(line) {
  const [indent, rest] = split(line);
  const m = listMark(rest);
  if (!m) return indent + "- [ ] " + rest;
  if (m.task !== null) return indent + rest.slice(m.length);
  return indent + m.mark + "[ ] " + rest.slice(m.length);
}

function toggleDone(line) {
  const [indent, rest] = split(line);
  const m = listMark(rest);
  if (!m || m.task === null) return line;
  return indent + m.mark + (m.task === " " ? "[x] " : "[ ] ") + rest.slice(m.length);
}

function quote(line) {
  if (line.startsWith("> ")) return line.slice(2);
  if (line.startsWith(">")) return line.slice(1);
  return "> " + line;
}

function bullet(line) {
  const [indent, rest] = split(line);
  const m = listMark(rest);
  if (m) return indent + rest.slice(m.length);
  return indent + "- " + rest;
}

/// Return in a list item or a quote: a new item with the same mark, the next number, and an
/// open task box. Return in an empty item ends the list. Null for a normal new line.
export function newline(s, from, to) {
  if (from !== to) return null;
  const { start, end } = lineRange(s, from, from);
  const before = s.slice(start, from);
  let quoted = "";
  let body = before;
  while (body.startsWith(">")) {
    const q = body.startsWith("> ") ? 2 : 1;
    quoted += body.slice(0, q);
    body = body.slice(q);
  }
  const [indent, rest] = split(body);
  const m = listMark(rest);
  if (!m && !quoted) return null;
  const text = rest.slice(m?.length ?? 0);
  const after = s.slice(from, end);
  if (!text.trim() && !after.trim()) {
    // An empty item: remove its mark, and the list ends.
    return { from: start, to: from, insert: "", anchor: start, head: start };
  }
  let next = "";
  if (m) {
    next = m.number !== null ? `${m.number + 1}${m.mark.slice(String(m.number).length)}` : m.mark;
    if (m.task !== null) next += "[ ] ";
  }
  const insert = "\n" + quoted + indent + next;
  return { from, to: from, insert, anchor: from + insert.length, head: from + insert.length };
}
