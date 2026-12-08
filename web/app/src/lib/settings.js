// The settings of the web client (F064), as Settings of the app: the theme, and the font, the
// font size, the line height, and the line width of the text. The browser keeps them in the local storage
// of the page. Each change applies at once.
//
// The Markdown option stays in its own key "chaoz-hide", with its command Alt+H. The quick
// capture keys of the app are global keys of macOS: a page cannot have them.

const KEY = "chaoz-settings";

export const THEMES = [
  ["system", "System"],
  ["light", "Light"],
  ["dark", "Dark"],
];

/// The fonts of the text of notes and outlines (F071), with their CSS font stacks. The app has the
/// same choice. Atkinson Hyperlegible Next is the default of both (ADR-043).
export const FONTS = [
  ["atkinson", "Atkinson Hyperlegible", '"Atkinson Hyperlegible Next", system-ui, sans-serif'],
  ["plex", "IBM Plex Sans", '"IBM Plex Sans", system-ui, sans-serif'],
  ["system", "System", '-apple-system, system-ui, "Segoe UI", Roboto, sans-serif'],
  ["serif", "Serif", 'ui-serif, "New York", "Iowan Old Style", Georgia, serif'],
];

/// The defaults: the look of the client before it had settings.
export const DEFAULTS = Object.freeze({ theme: "system", font: "atkinson", fontSize: 16, lineHeight: 1.5, lineWidth: 72 });
export const LIMITS = Object.freeze({ fontSize: [11, 28], lineHeight: [1, 2], lineWidth: [40, 120] });

const clamp = (v, [lo, hi], d) => (Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);

/// Settings that are complete and in their limits, from any value. `lineWidth` null is the full
/// width.
export function clean(value) {
  const v = value && typeof value === "object" ? value : {};
  return {
    theme: THEMES.some(([t]) => t === v.theme) ? v.theme : DEFAULTS.theme,
    font: FONTS.some(([f]) => f === v.font) ? v.font : DEFAULTS.font,
    fontSize: Math.round(clamp(Number(v.fontSize), LIMITS.fontSize, DEFAULTS.fontSize)),
    lineHeight: Math.round(clamp(Number(v.lineHeight), LIMITS.lineHeight, DEFAULTS.lineHeight) * 20) / 20,
    lineWidth: v.lineWidth === null ? null : Math.round(clamp(Number(v.lineWidth ?? DEFAULTS.lineWidth), LIMITS.lineWidth, DEFAULTS.lineWidth)),
  };
}

export function load(storage = globalThis.localStorage) {
  try {
    return clean(JSON.parse(storage.getItem(KEY) ?? "{}"));
  } catch {
    return clean({});
  }
}

export function save(settings, storage = globalThis.localStorage) {
  storage.setItem(KEY, JSON.stringify(clean(settings)));
}

/// The CSS values of the settings. A character of the text font is about half its size: 72
/// characters are 36em.
export function cssValues(s) {
  return {
    "--note-font": (FONTS.find(([f]) => f === s.font) ?? FONTS[0])[2],
    "--reading-size": `${s.fontSize}px`,
    "--reading-height": String(s.lineHeight),
    "--reading-width": s.lineWidth === null ? "none" : `${s.lineWidth / 2}em`,
    // The outline has room for 16 more characters, for the indent of its items.
    "--outline-width": s.lineWidth === null ? "none" : `${(s.lineWidth + 16) / 2}em`,
  };
}

/// Puts the settings on the page: the theme as `data-theme` of the root, the rest as CSS values.
export function apply(s, root = document.documentElement) {
  if (s.theme === "system") delete root.dataset.theme;
  else root.dataset.theme = s.theme;
  for (const [k, v] of Object.entries(cssValues(s))) root.style.setProperty(k, v);
}
