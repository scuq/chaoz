// The texts and the checks of Settings › AI Endpoints (F064), the same as EndpointText of the
// app: the scope and the rights of an endpoint, the form of a new endpoint, and a line of the log.

/// "All notes", "#tag", or "1 note", with "+ shared" for the notes that other users share.
export function scopeText(e) {
  let base = "All notes";
  if (e.scope === "tag") base = `#${e.tag}`;
  else if (e.scope === "notes") base = e.notes.length === 1 ? "1 note" : `${e.notes.length} notes`;
  return e.shared ? `${base} + shared` : base;
}

/// "read", "read, write", "read, write, create", with ", ends" for an end date and
/// ", marks #tag" for a mark tag (F083).
export function rightsText(e) {
  return ["read", ...(e.write ? ["write"] : []), ...(e.create ? ["create"] : [])].join(", ") + (e.ends_ms ? ", ends" : "") + (e.mark ? `, marks #${e.mark}` : "");
}

/// The body of a new or a changed endpoint from the form: { spec } or { error }. `ends` is a
/// Date or null. The scope `kept` keeps `keptNotes`, the notes of the endpoint that the form changes.
export function endpointSpec({ name, scope, tag, openNote, keptNotes = [], shared, write, create, ends, mark = "" }) {
  const n = name.trim();
  if (!n) return { error: "Type a name for the endpoint." };
  const m = mark.trim().replace(/^#+/, "");
  if (/[\s#]/.test(m)) return { error: "The mark tag is one word with no space." };
  const spec = { name: n, scope: "all", shared, write, create, ends_ms: ends ? ends.getTime() : 0, mark: m };
  if (scope === "tag") {
    const t = tag.trim().replace(/^#+/, "");
    if (!t) return { error: "Type the tag of the notes." };
    Object.assign(spec, { scope: "tag", tag: t });
  } else if (scope === "notes") {
    if (!openNote) return { error: "Open a note first." };
    Object.assign(spec, { scope: "notes", notes: [openNote] });
  } else if (scope === "kept") {
    if (!keptNotes.length) return { error: "Open a note first." };
    Object.assign(spec, { scope: "notes", notes: keptNotes });
  }
  return { spec };
}

/// The fields of the form for an endpoint that the user changes. `ends` is "YYYY-MM-DD" or null.
export function endpointForm(e) {
  const day = e.ends_ms ? new Date(e.ends_ms) : null;
  return {
    name: e.name,
    scope: e.scope === "notes" ? "kept" : e.scope,
    tag: e.tag ?? "",
    keptNotes: e.scope === "notes" ? e.notes : [],
    shared: e.shared,
    write: e.write,
    create: e.create,
    ends: day && `${day.getFullYear()}-${two(day.getMonth() + 1)}-${two(day.getDate())}`,
    mark: e.mark ?? "",
  };
}

/// The end of a day of a date field, "YYYY-MM-DD", in the time zone of the browser.
export function endOfDay(day) {
  return new Date(`${day}T23:59:59`);
}

const two = (n) => String(n).padStart(2, "0");

/// "2026-12-07 14:03:09  read_note  Title": one call of the log. `title(id)` gives the title of a
/// note, or nothing for a note that is not on this device.
export function callLine(c, title) {
  const d = new Date(c.at_ms);
  const at = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}:${two(d.getSeconds())}`;
  return c.note ? `${at}  ${c.tool}  ${title(c.note) ?? c.note}` : `${at}  ${c.tool}`;
}
