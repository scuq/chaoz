// The texts and the checks of Settings › AI Endpoints (F064), the same as EndpointText of the
// app: the scope and the rights of an endpoint, the form of a new endpoint, and a line of the log.

/// "All notes", "#tag", or "1 note", with "+ shared" for the notes that other users share.
export function scopeText(e) {
  let base = "All notes";
  if (e.scope === "tag") base = `#${e.tag}`;
  else if (e.scope === "notes") base = e.notes.length === 1 ? "1 note" : `${e.notes.length} notes`;
  return e.shared ? `${base} + shared` : base;
}

/// "read", "read, write", "read, write, create", with ", ends" for an end date.
export function rightsText(e) {
  return ["read", ...(e.write ? ["write"] : []), ...(e.create ? ["create"] : [])].join(", ") + (e.ends_ms ? ", ends" : "");
}

/// The body of a new endpoint from the form: { spec } or { error }. `ends` is a Date or null.
export function endpointSpec({ name, scope, tag, openNote, shared, write, create, ends }) {
  const n = name.trim();
  if (!n) return { error: "Type a name for the endpoint." };
  const spec = { name: n, scope: "all", shared, write, create, ends_ms: ends ? ends.getTime() : 0 };
  if (scope === "tag") {
    const t = tag.trim().replace(/^#+/, "");
    if (!t) return { error: "Type the tag of the notes." };
    Object.assign(spec, { scope: "tag", tag: t });
  } else if (scope === "notes") {
    if (!openNote) return { error: "Open a note first." };
    Object.assign(spec, { scope: "notes", notes: [openNote] });
  }
  return { spec };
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
