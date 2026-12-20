// The tag line of a note (F075): the second line of the text, when it holds only #tags. The
// clients draw it as badges, with a button to add a tag and a button on each badge to remove it.
// It stays text, so the sync, the search, the views, and the AI tools see the tags as before.
//
// The functions read only the first two lines of `text`: a caller can give the start of a long
// text. A change is { at, delete, insert, removed } in UTF-16 units of the text, with the text
// that it removed, so that a caller can undo it.

// A tag as the core finds it (markdown.rs `tags`): "#", a letter or a digit, up to a space, and
// not a colour code such as #E05252 (ADR-046).
const tagWord = /^#(?!(?:[0-9a-f]{6}|[0-9a-f]{8}|(?=[0-9]*[a-f])[0-9a-f]{3,4})$)[\p{L}\p{N}]\S*$/iu;

/// True for a line that has one or more tags and nothing else.
export function isTagLine(line) {
  const words = line.trim().split(/\s+/);
  return words[0] !== "" && words.every((w) => tagWord.test(w));
}

/// The first two lines: [title, second line or null, the end of the title].
function head(text) {
  const nl = text.indexOf("\n");
  if (nl < 0) return [text, null, text.length];
  const end = text.indexOf("\n", nl + 1);
  return [text.slice(0, nl), text.slice(nl + 1, end < 0 ? text.length : end), nl];
}

/// The tag line of the text: { from, to, tags } with the offsets of the line and its tags
/// without "#", or null.
export function tagLineOf(text) {
  const [, second, nl] = head(text);
  if (second === null || !isTagLine(second)) return null;
  return { from: nl + 1, to: nl + 1 + second.length, tags: second.trim().split(/\s+/).map((w) => w.slice(1)) };
}

/// The name of a tag from what the user typed: no "#", no spaces, and a letter or a digit first.
/// Null if nothing is left.
export function cleanTag(typed) {
  const t = typed.trim().replace(/^#+/, "").replace(/\s+/g, "-");
  return tagWord.test(`#${t}`) ? t : null;
}

/// The change that adds the tag to the tag line, or makes the tag line under the title. Null if
/// the tag line has the tag (the case does not count, as in the core).
export function addTag(text, tag) {
  const line = tagLineOf(text);
  if (line?.tags.some((t) => t.toLowerCase() === tag.toLowerCase())) return null;
  if (line) {
    const end = line.from + text.slice(line.from, line.to).trimEnd().length;
    return { at: end, delete: 0, insert: ` #${tag}`, removed: "" };
  }
  const [, , nl] = head(text);
  return { at: nl, delete: 0, insert: `\n#${tag}`, removed: "" };
}

/// The change that removes the tag from the tag line, with the line if it was the last tag.
/// Null if the tag line does not have the tag.
export function removeTag(text, tag) {
  const line = tagLineOf(text);
  if (!line) return null;
  const words = line.tags;
  const k = words.findIndex((t) => t.toLowerCase() === tag.toLowerCase());
  if (k < 0) return null;
  if (words.length === 1) return { at: line.from - 1, delete: line.to - line.from + 1, insert: "", removed: text.slice(line.from - 1, line.to) };
  const rest = words.filter((_, i) => i !== k).map((t) => `#${t}`).join(" ");
  return { at: line.from, delete: line.to - line.from, insert: rest, removed: text.slice(line.from, line.to) };
}

/// The text after a change.
export const applyChange = (text, c) => text.slice(0, c.at) + c.insert + text.slice(c.at + c.delete);
