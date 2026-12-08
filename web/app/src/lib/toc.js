// The table of contents of a text note (F073): a line [[_TOC_]], as in GitLab, shows the headings
// of the note as links. The text does not change.

const tocLine = /^ {0,3}\[\[_toc_\]\]\s*$/i;
const headingLine = /^ {0,3}(#{1,6})(?:\s+(.*?))?\s*$/;

/// True for the line of a table of contents.
export const isToc = (text) => tocLine.test(text);

/// The text of a heading without its closing #s.
const headingText = (t) => (t ?? "").replace(/\s+#+$/, "").replace(/^#+$/, "").trim();

/// The headings in the lines: [{ level, text, line }] with the number of the line from 1.
/// `skip(n)` is true for a line in a code block.
export function headings(lines, skip = () => false) {
  const out = [];
  lines.forEach((text, k) => {
    const m = headingLine.exec(text);
    if (!m || skip(k + 1)) return;
    const t = headingText(m[2]);
    if (t) out.push({ level: m[1].length, text: t, line: k + 1 });
  });
  return out;
}

/// The depth of each heading in the list: the smallest level of the list has depth 0, so a note
/// with only ## headings does not start indented.
export function depths(list) {
  const top = Math.min(...list.map((h) => h.level));
  return list.map((h) => h.level - top);
}
