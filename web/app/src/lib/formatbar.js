// The switch of the format bar (F096): a small bar at the bottom of a text note with the common
// Markdown commands. It shows by default; the web client keeps the choice in the browser, the
// Mac app in its settings.

const KEY = "chaoz-format-bar";
let shown = (() => {
  try {
    return globalThis.localStorage?.getItem(KEY) !== "0";
  } catch {
    return true;
  }
})();
const listeners = new Set();

/// True if the format bar shows.
export const formatBarShown = () => shown;

/// Shows or hides the format bar of each editor. `keep` stores the choice in the browser.
export function setFormatBarShown(on, keep = true) {
  on = !!on;
  if (keep) {
    try {
      globalThis.localStorage?.setItem(KEY, on ? "1" : "0");
    } catch {
      // A page with no storage keeps the choice until it closes.
    }
  }
  if (on === shown) return;
  shown = on;
  for (const f of listeners) f(on);
}

/// Calls `f(on)` at each change of the switch. Gives the function that stops it.
export function onFormatBar(f) {
  listeners.add(f);
  return () => listeners.delete(f);
}
