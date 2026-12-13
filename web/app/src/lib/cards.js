import { plain } from "./preview.js";

const coverLine = /(?:^|\n)!\[Cover\]\(att:([a-f0-9]{64})\)(?=\r?\n|$)/i;
const seasonTitle = /^season\s+\d+\b/i;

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

function itemTitle(item) {
  return plain(item.text.split("\n", 1)[0]) || "Untitled";
}

export function detailText(item) {
  return item.text.replace(coverLine, "").trim();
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
  return { item, title, status, detail: statusText.join(" · ") };
}

function entry(item, kind) {
  const [heading, ...meta] = itemTitle(item).split(/\s+·\s+/);
  const title = kind === "card" ? itemTitle(item) : heading;
  const seasons = kind === "series" ? item.children.filter((child) => seasonTitle.test(itemTitle(child))).map(season) : [];
  const notes = item.children.filter((child) => !seasons.some(({ item }) => item === child));
  const next = seasons.find(({ item }) => item.state !== "done");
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
