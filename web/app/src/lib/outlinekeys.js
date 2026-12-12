// The commands of the command mode of the outline (F059): the letters of the app (F013,
// LetterCommands.swift), and the list for the palette with the key of each command.

/// The letters of the command mode: one or two letters for each command. The first letter names
/// the family: d delete, y copy, m move, z fold, f focus, g go.
export const LETTERS = {
  j: "down",
  k: "up",
  J: "extendDown",
  K: "extendUp",
  h: "collapseOrParent",
  l: "expand",
  gg: "first",
  G: "last",
  go: "openAsNote",
  i: "editStart",
  a: "editEnd",
  ee: "editEnd",
  o: "addBelow",
  O: "addAbove",
  dd: "trash",
  yy: "copy",
  ">>": "indent",
  "<<": "outdent",
  tt: "task",
  mj: "moveDown",
  mk: "moveUp",
  mt: "moveToTop",
  mb: "moveToEnd",
  zc: "collapse",
  zo: "expandBranch",
  zM: "collapseAll",
  zR: "expandAll",
  zd: "hideDone",
  ff: "focusBranch",
  fu: "focusParent",
  u: "undo",
  yp: "duplicate",
  p: "paste",
};

/// True if a command starts with the letters and has more of them.
export const isPrefix = (keys) => Object.keys(LETTERS).some((k) => k.length > keys.length && k.startsWith(keys));

/// The commands of the outline for the palette, with their keys. `mac` gives the keys of a Mac.
export function outlineCommands(mac) {
  const cmd = (k) => (mac ? `⌘${k}` : `Ctrl+${k}`);
  const alt = (k) => (mac ? `⌥${k}` : `Alt+${k}`);
  return [
    ["Add an item below", "addBelow", mac ? "↩" : "Enter"],
    ["Add an item above", "addAbove", mac ? "⌥↩" : "Alt+Enter"],
    ["Add a child item", "addChild", mac ? "⇧↩" : "Shift+Enter"],
    ["Edit the item", "editEnd", "F2"],
    ["Indent the items", "indent", "Tab"],
    ["Outdent the items", "outdent", mac ? "⇧Tab" : "Shift+Tab"],
    ["Move the item up", "moveUp", mac ? "⌘⇧↑" : "Ctrl+Shift+Up"],
    ["Move the item down", "moveDown", mac ? "⌘⇧↓" : "Ctrl+Shift+Down"],
    ["Move the item to the top of its level", "moveToTop", "m t"],
    ["Move the item to the end of its level", "moveToEnd", "m b"],
    ["Make a task or a plain item", "task", alt("T")],
    ["Mark done or open", "done", "Space"],
    ["Mark done with a note", "doneNote", mac ? "⇧Space" : "Shift+Space"],
    ["Move the items to the trash", "trash", mac ? "⌫" : "Delete"],
    ["Duplicate the items", "duplicate", cmd("D")],
    ["Undo the last outline command", "undo", cmd("Z")],
    ["Copy the items as Markdown", "copy", "y y"],
    ["Paste the lines as items", "paste", "p"],
    ["Select all items", "selectAll", cmd("A")],
    ["Collapse all", "collapseAll", "1"],
    ["Collapse to depth 2", "depth2", "2"],
    ["Collapse to depth 3", "depth3", "3"],
    ["Expand all", "expandAll", "0"],
    ["Focus on the branch", "focusBranch", mac ? "⇧→" : "Shift+Right"],
    ["Focus on the parent", "focusParent", mac ? "⇧←" : "Shift+Left"],
    ["Hide or show the done items", "hideDone", alt("D")],
    ["Show or hide the done notes", "doneNotes", alt("J")],
    ["Make a checklist or an outline", "checklist", ""],
    ["Uncheck all items", "uncheckAll", ""],
    ["Open the item as a note", "openAsNote", "g o"],
  ].map(([title, name, key]) => ({ title, name, key }));
}
