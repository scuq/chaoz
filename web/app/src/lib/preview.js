// The text of a note as the note list shows it: the title, and a preview of the text after it
// without the Markdown marks. The same rules as NotePreview.swift of the app (F023).

const marker = /^<!-- outline:[A-Za-z0-9_-]+ -->$/;
// A table of contents (F073) is no text.
const toc = /^\[\[_toc_\]\]$/i;

/// The lines of the text that have content, trimmed, without the marker lines of note parts.
function lines(text) {
  return text
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l && !marker.test(l) && !toc.test(l));
}

const lineMarks = [/^#{1,6}\s+/, /^#{1,6}$/, /^([-*+]|\d{1,9}[.)])\s+/, /^\[[ xX]\]\s+/];
const inline = [
  [/!\[([^\]]*)\]\([^)]*\)/g, ""], // an image
  [/\[\[([^\]]+)\]\]/g, "$1"], // a wiki link
  [/\[([^\]]*)\]\([^)\s]*\)/g, "$1"], // a link
  [/(\*\*|__)(\S(?:.*?\S)?)\1/g, "$2"], // strong
  [/(?<![\w*])\*(\S(?:.*?\S)?)\*(?!\*)/g, "$1"], // emphasis with *
  [/(?<!\w)_(\S(?:.*?\S)?)_(?!\w)/g, "$1"], // emphasis with _
  [/~~(.+?)~~/g, "$1"], // strikethrough
  [/`+([^`]+)`+/g, "$1"], // code
];

/// One line without the marks of headings, quotes, lists, tasks, emphasis, code, links, images,
/// and tables.
export function plain(line) {
  let s = line;
  while (s.startsWith(">")) s = s.slice(1).trim();
  for (const p of lineMarks) s = s.replace(p, "");
  for (const [p, to] of inline) s = s.replace(p, to);
  if (s.startsWith("|")) {
    s = s
      .split("|")
      .map((c) => c.trim())
      .filter((c) => c)
      .join(" · ");
  }
  return s.trim();
}

/// A table rule (|---|:-:|) or a horizontal rule (---, ***).
function isRule(l) {
  return /^[|\-:* _]+$/.test(l) && (l.includes("-") || l.startsWith("***"));
}

/// The first line with content, as plain text.
export function title(text) {
  const first = lines(text)[0];
  const t = first ? plain(first) : "";
  return t ? [...t].slice(0, 80).join("") : "New note";
}

/// The lines after the title as plain text in one paragraph, for two lines of the list. Code
/// blocks, fences, table rules, and horizontal rules are left out.
export function preview(text, limit = 240) {
  let out = "";
  let inFence = false;
  for (const l of lines(text).slice(1)) {
    if (/^ {0,3}(`{3,}|~{3,})/.test(l)) {
      inFence = !inFence;
      continue;
    }
    if (inFence || isRule(l)) continue;
    const p = plain(l);
    if (!p) continue;
    out += (out ? " " : "") + p;
    if (out.length >= limit) break;
  }
  return [...out].slice(0, limit).join("");
}

/// The hashes of the images of attachments in a text, up to `limit`.
export function imageHashes(text, limit = 3) {
  const out = [];
  for (const m of text.matchAll(/!\[[^\]\n]*\]\(att:([0-9a-fA-F]{64})\)/g)) {
    const hash = m[1].toLowerCase();
    if (!out.includes(hash)) out.push(hash);
    if (out.length >= limit) break;
  }
  return out;
}
