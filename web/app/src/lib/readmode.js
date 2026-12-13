// The read mode of a note: a note opens for reading, and a click on Edit makes it editable.
// The read mode is on by default; the web client keeps the choice in the browser.

const KEY = "chaoz-read-mode";
let on = (() => {
  try {
    return globalThis.localStorage?.getItem(KEY) !== "0";
  } catch {
    return true;
  }
})();

/// True if a note opens in the read mode.
export const readModeOn = () => on;

/// Sets if a note opens in the read mode. `keep` stores the choice in the browser.
export function setReadModeOn(value, keep = true) {
  on = !!value;
  if (!keep) return;
  try {
    globalThis.localStorage?.setItem(KEY, on ? "1" : "0");
  } catch {
    // A page with no storage keeps the choice until it closes.
  }
}

/// True if the note opens in the edit mode: the read mode is off, or the note is new or empty.
export function opensEditing(note) {
  if (!on || !note) return true;
  if (note.outline) return note.focus === "edit" || !note.outline.note.children.length;
  return !note.text?.trim();
}
