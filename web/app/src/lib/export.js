// The export of a note with its outline (F060): Markdown, and OPML for other outliners. The
// items follow the text of the note (ADR-023). The same text as OutlineExport.swift of the app.
import { markdownList } from "./outline.js";
import { title } from "./preview.js";

const PREFIX = "<!-- outline:";
const SUFFIX = " -->";

/// The text without the marker lines of ADR-022 (superseded by ADR-023), as NoteParts.strip.
export function strip(text) {
  if (!text.includes(PREFIX)) return text;
  return text
    .split("\n")
    .filter((l) => {
      const t = l.trim();
      return !(t.startsWith(PREFIX) && t.endsWith(SUFFIX) && t.length > PREFIX.length + SUFFIX.length && /^[A-Za-z0-9_-]+$/.test(t.slice(PREFIX.length, -SUFFIX.length)));
    })
    .join("\n");
}

/// The text of the note, then the items as a Markdown list.
export function markdown(text, items) {
  text = strip(text);
  if (!items.length) return text;
  const body = text.replace(/^\n+|\n+$/g, "");
  return (body ? body + "\n\n" : "") + markdownList(items);
}

const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/\n/g, "&#10;");

/// OPML 2.0: the note is the top outline, with its text after the title as its note, and the
/// items below it.
export function opml(text, items) {
  text = strip(text);
  const name = title(text);
  const prose = text.split("\n").slice(1).join("\n").trim();
  let out = '<?xml version="1.0" encoding="UTF-8"?>\n<opml version="2.0">\n';
  out += `  <head>\n    <title>${escape(name)}</title>\n  </head>\n  <body>\n`;
  out += `    <outline text="${escape(name)}"` + (prose ? ` _note="${escape(prose)}"` : "");
  if (!items.length) out += "/>\n";
  else {
    out += ">\n";
    for (const c of items) out += outline(c, 3);
    out += "    </outline>\n";
  }
  return out + "  </body>\n</opml>\n";
}

function outline(n, level) {
  const pad = "  ".repeat(level);
  const lines = n.text.split("\n");
  let attrs = `text="${escape(lines[0])}"`;
  if (lines.length > 1) attrs += ` _note="${escape(lines.slice(1).join("\n"))}"`;
  if (n.state) attrs += ` _status="${n.state === "done" ? "checked" : "unchecked"}"`;
  if (!n.children.length) return `${pad}<outline ${attrs}/>\n`;
  return `${pad}<outline ${attrs}>\n${n.children.map((c) => outline(c, level + 1)).join("")}${pad}</outline>\n`;
}

/// The file name of an export: the title of the note, with no slash.
export const fileName = (text, ext) => `${title(strip(text)).replace(/[/\\:]/g, "-")}.${ext}`;

/// Back up all notes (F079): the worker makes the zip of all notes and their attachments, and the
/// browser downloads it. Gives a sentence for the user.
export async function backupAll(call, now = new Date()) {
  const b = await call("backup");
  const day = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
  download(`chaoz-backup-${day}.zip`, b.zip, "application/zip");
  const missing = b.missing ? ` ${b.missing} attachments are not on this device yet and are not in the backup.` : "";
  return `Backed up ${b.notes} notes and ${b.attachments} attachments.${missing}`;
}

/// Gives the text to the browser as a download.
export function download(name, text, type) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
