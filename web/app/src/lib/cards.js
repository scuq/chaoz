import { plain } from "./preview.js";

const coverLine = /(?:^|\n)!\[Cover\]\(att:([a-f0-9]{64})\)(?=\r?\n|$)/i;
// A personal rating, such as "Rating: 4/5", on a line after the title line.
const ratingLine = /\nrating:[ \t]*([1-5])[ \t]*\/[ \t]*5[ \t]*(?=\r?\n|$)/i;
const seasonTitle = /^season\s+\d+\b/i;
const episodeTitle = /^(?:episode|ep\.?|e)\s*\d+\b/i;
// "4 of 10 watched", "4/10 episodes watched", "watched 4 of 10", "Episode 4 of 10".
const progressText = [
  /\b(\d+)\s*(?:\/|of)\s*(\d+)\s*(?:episodes?\s+)?watched\b/i,
  /\bwatched\s*(\d+)\s*(?:\/|of)\s*(\d+)\b/i,
  /\bepisode\s*(\d+)\s*(?:\/|of)\s*(\d+)\b/i,
];

/// The episodes watched of a season: { watched, total } from its episode items (done or not), or
/// from a text such as "4 of 10 watched". Null if the season tells nothing of its episodes.
export function episodeProgress(item) {
  const episodes = item.children.filter((child) => episodeTitle.test(itemTitle(child)));
  if (episodes.length) return { watched: episodes.filter((child) => child.state === "done").length, total: episodes.length };
  for (const re of progressText) {
    const m = item.text.match(re);
    if (m && +m[2] > 0) return { watched: Math.min(+m[1], +m[2]), total: +m[2] };
  }
  return null;
}

/// The watch state of an item: "watched", "partial" (some episodes), or "unwatched".
export function watchState(item, progress = null) {
  if (item.state === "done") return "watched";
  if (progress && progress.watched >= progress.total) return "watched";
  if (progress && progress.watched > 0) return "partial";
  return "unwatched";
}

export function coverHash(text) {
  return text.match(coverLine)?.[1].toLowerCase();
}

export function coverChange(text, hash) {
  const match = text.match(coverLine);
  const marker = `![Cover](att:${hash})`;
  if (match) {
    const prefix = match[0].startsWith("\n") ? "\n" : "";
    return { at: match.index, delete: match[0].length, insert: prefix + marker };
  }
  return { at: text.length, delete: 0, insert: "\n" + marker };
}

/// The rating of an item from 1 to 5, or 0 if it has none.
export function rating(text) {
  return +(text.match(ratingLine)?.[1] ?? 0);
}

/// The change that sets the rating line to `value`, or removes it for 0. Null if nothing changes.
export function ratingChange(text, value) {
  const match = text.match(ratingLine);
  const line = value ? `\nRating: ${value}/5` : "";
  if (match) return match[0] === line ? null : { at: match.index, delete: match[0].length, insert: line };
  return value ? { at: text.replace(/\n+$/, "").length, delete: 0, insert: line } : null;
}

function itemTitle(item) {
  return plain(item.text.split("\n", 1)[0]) || "Untitled";
}

export function detailText(item) {
  return item.text.replace(coverLine, "").replace(ratingLine, "").trim();
}

function releaseStatus(text) {
  if (/\b(?:releasing weekly|currently releasing)\b/i.test(text)) return "Releasing weekly";
  if (/\bavailable\b/i.test(text) && !/\b(?:not (?:yet )?available|availability not verified)\b/i.test(text)) return "Available";
  if (/\b(?:completed airing|finished airing)\b/i.test(text)) return "Aired";
  if (/\b(?:confirmed|renewed|premiere|upcoming|release date tba)\b/i.test(text) || /\bannounced\b/i.test(text) && !/\bnot (?:yet )?announced\b/i.test(text)) return "Announced";
  return "";
}

function season(item) {
  const [title, ...parts] = itemTitle(item).split(/\s+·\s+/);
  const statusText = parts.filter((part) => !/^watched$/i.test(part));
  const status = releaseStatus(statusText.join(" "));
  const progress = episodeProgress(item);
  return { item, title, status, detail: statusText.join(" · "), progress, watch: watchState(item, progress) };
}

function entry(item, kind) {
  const [heading, ...meta] = itemTitle(item).split(/\s+·\s+/);
  const title = kind === "card" ? itemTitle(item) : heading;
  const seasons = kind === "series" ? item.children.filter((child) => seasonTitle.test(itemTitle(child))).map(season) : [];
  const notes = item.children.filter((child) => !seasons.some(({ item }) => item === child));
  const next = seasons.find(({ watch }) => watch !== "watched");
  const finished = kind === "series" && (seasons.length ? !next : item.state === "done" || meta.some((part) => /^fully watched$/i.test(part)));
  return { item, kind, title, meta: seasons.length ? meta.filter((part) => !/^fully watched$/i.test(part)) : meta, seasons, notes, next, finished };
}

export function cardGroups(note, view) {
  if (view === "cards") return [{ title: "", entries: note.children.map((item) => entry(item, "card")) }];
  const series = [];
  const movies = [];
  const other = [];
  for (const item of note.children) {
    const heading = itemTitle(item).toLowerCase();
    if (["tv series", "series", "tv shows"].includes(heading)) {
      series.push(...item.children.map((child) => entry(child, "series")));
    } else if (["movies", "films"].includes(heading)) {
      movies.push(...item.children.filter((child) => !/^no (?:watched )?(?:movies|films)(?: recorded)? yet\.?$/i.test(itemTitle(child))).map((child) => entry(child, "movie")));
    } else {
      other.push(entry(item, "card"));
    }
  }
  return [
    { title: "TV series", entries: series.filter((card) => !card.finished), finished: series.filter((card) => card.finished) },
    { title: "Movies", entries: movies },
    ...(other.length ? [{ title: "Other items", entries: other }] : []),
  ];
}
