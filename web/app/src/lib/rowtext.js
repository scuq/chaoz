// The text of a row of the outline that the user does not edit (ADR-038): HTML with the styles
// of the editor, from the styler of the app. Only the row in the edit has an editor.
import { style, fences } from "./styler.js";
import { isDoneLine, doneText } from "./donenote.js";

// The styles that change the space or the font of the whole line.
const lineStyles = /^(heading[1-6]|codeBlock|fence|tableRow|tableRule|rule)$/;
const escape = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const cache = new Map();

/// The HTML of the text of an item: one div for each line, with a span for each run of the same
/// styles. With `hide`, the Markdown characters draw nothing, except the ">" of a quote
/// (ADR-014), because the row has no cursor. The done notes (F091), the lines "done: ..." after
/// the first, hide behind a mark at the end, unless `doneNotes` is true.
export function rowHTML(text, hide, doneNotes = false) {
  const key = (hide ? "1" : "0") + (doneNotes ? "1" : "0") + text;
  let html = cache.get(key);
  if (html !== undefined) return html;
  html = "";
  const starts = new Set(fences(text));
  let fence = false;
  let at = 0;
  const notes = [];
  text.split("\n").forEach((line, i) => {
    const isFence = starts.has(at);
    at += line.length + 1;
    if (i > 0 && !fence && isDoneLine(line)) {
      if (doneNotes) html += lineHTML(line, false, hide, false).replace('class="cz-row-line', 'class="cz-row-line cz-row-doneNote');
      else notes.push(doneText(line));
      return;
    }
    html += lineHTML(line, fence, hide, isFence);
    if (isFence) fence = !fence;
  });
  if (notes.length) {
    const t = escape(notes.join("\n"));
    html = `${html.slice(0, -"</div>".length)}<span class="cz-done-mark" title="${t}" aria-label="Done note: ${t}">✎</span></div>`;
  }
  if (cache.size > 20000) cache.clear();
  cache.set(key, html);
  return html;
}

function lineHTML(line, inFence, hide, isFence) {
  if (!line) return '<div class="cz-row-line"><br></div>';
  const list = [];
  style(line, inFence, (from, to, name) => from < to && list.push([from, to, name]), isFence);
  const lineClasses = [...new Set(list.filter(([, , n]) => lineStyles.test(n)).map(([, , n]) => `cz-line-${n}`))];
  // The edges of the runs: between two edges each character has the same styles.
  const edges = new Set([0, line.length]);
  for (const [a, b] of list) edges.add(a).add(b);
  const cuts = [...edges].sort((a, b) => a - b);
  let out = "";
  for (let k = 0; k + 1 < cuts.length; k++) {
    const a = cuts[k];
    const b = cuts[k + 1];
    const names = list.filter(([x, y]) => x <= a && b <= y).map(([, , n]) => n);
    if (hide && names.includes("syntax") && line.charCodeAt(a) !== 62) continue;
    const t = escape(line.slice(a, b));
    out += names.length ? `<span class="${[...new Set(names)].map((n) => `cz-${n}`).join(" ")}">${t}</span>` : t;
  }
  return `<div class="cz-row-line ${lineClasses.join(" ")}">${out || "<br>"}</div>`;
}
