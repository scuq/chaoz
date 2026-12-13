// Links in a note (F096): find a link at a place of a line, the web addresses with no Markdown,
// a short text for a long address, and the Markdown that a paste of an address makes.

/// The longest text of a link that a paste makes, without the "…".
export const SHORT = 40;

/// The web address of a link that a click may open: http, https, or mailto.
export const openable = (url) => /^(https?:\/\/|mailto:)\S+$/i.test(url);

/// A short text for an address: no scheme and no "www.", cut at `max` characters with "…".
export function shortUrl(url, max = SHORT) {
  let s = url.replace(/^[a-z][a-z0-9+.-]*:\/\//i, "").replace(/^www\./i, "").replace(/^mailto:/i, "");
  if (s.endsWith("/") && s.indexOf("/") === s.length - 1) s = s.slice(0, -1);
  if (s.length <= max) return s;
  // Cut at a mark between two words near the end, not in a word.
  let cut = s.slice(0, max);
  const at = Math.max(...["/", "-", "_", "?", "&", "=", ".", "#"].map((c) => cut.lastIndexOf(c)));
  if (at > max - 15 && /[A-Za-z0-9]/.test(s[max] ?? "")) cut = cut.slice(0, at);
  return cut.replace(/[\s/?&=#._-]+$/, "") + "…";
}

/// The links "[text](url)" of a line: { from, to, textFrom, textTo, urlFrom, urlTo, url }, in
/// offsets of the line. "![…](…)" is an image, not a link.
export function markdownLinks(line) {
  const out = [];
  const re = /\[((?:[^\[\]`]|`[^`]*`)*)\]\(([^()\s]+)\)/g;
  for (let m; (m = re.exec(line)); ) {
    if (m.index > 0 && line[m.index - 1] === "!") continue;
    const textFrom = m.index + 1;
    const textTo = textFrom + m[1].length;
    out.push({ from: m.index, to: m.index + m[0].length, textFrom, textTo, urlFrom: textTo + 2, urlTo: textTo + 2 + m[2].length, url: m[2] });
  }
  return out;
}

/// The web addresses of a line with no Markdown around them: { from, to, url }. A trailing
/// mark of a sentence is not part of the address.
export function bareUrls(line, links = markdownLinks(line)) {
  const out = [];
  const re = /\bhttps?:\/\/[^\s<>()\[\]"'`]+/gi;
  for (let m; (m = re.exec(line)); ) {
    const from = m.index;
    if (links.some((l) => from >= l.from && from < l.to)) continue;
    if (from > 0 && "<(".includes(line[from - 1])) continue;
    const url = m[0].replace(/[.,;:!?]+$/, "");
    out.push({ from, to: from + url.length, url });
  }
  return out;
}

/// The link of a line at the offset `at`: { url, from, to, … } of a Markdown link or a bare
/// address, or null.
export function linkAt(line, at) {
  const links = markdownLinks(line);
  const l = links.find((k) => at >= k.from && at <= k.to);
  if (l) return l;
  return bareUrls(line, links).find((u) => at >= u.from && at <= u.to) ?? null;
}

/// The text of a paste that is one web address, or null.
export function pastedUrl(text) {
  const t = (text ?? "").trim();
  return /^https?:\/\/\S+$/i.test(t) && t.length < 8000 ? t : null;
}

/// The Markdown that a paste of `url` makes: the selected text as the text of the link, or a
/// short text of the address. Null where the paste stays as it is: in the address of a link,
/// or in a code span.
export function pasteLink(before, selected, url) {
  if (/\]\([^)\s]*$/.test(before)) return null;
  if (((before.match(/`/g) ?? []).length) % 2 === 1) return null;
  const text = selected && !selected.includes("\n") ? selected.replace(/[\[\]]/g, "") : shortUrl(url);
  return `[${text}](${url})`;
}
