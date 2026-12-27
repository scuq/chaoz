import assert from "node:assert/strict";
import { test } from "node:test";
import { Outline } from "../src/lib/outline.js";
import { cardGroups, coverChange, coverHash, detailText, episodeProgress, rating, ratingChange, watchState } from "../src/lib/cards.js";

test("the watch preset reads the existing hierarchy and task states", () => {
  const outline = new Outline([
    ["note", "", "Watch Tracker"],
    ["tv", "note", "TV series"],
    ["show", "tv", "Bad Monkey (2024–) · Apple TV · Ongoing"],
    ["first", "show", "Season 1 · 10 episodes · Watched", "done"],
    ["second", "show", "Season 2 · 10 episodes · Releasing weekly", "open"],
    ["third", "show", "Season 3 · Confirmed · Release date TBA", "open"],
    ["source", "show", "Release information verified"],
    ["lost", "tv", "Lost · ABC"],
    ["lost-season", "lost", "Season 1 · 25 episodes", "done"],
    ["films", "note", "Movies"],
    ["placeholder", "films", "No watched movies recorded yet."],
    ["film", "films", "A film", "open"],
    ["extra", "note", "Notes"],
  ], async () => []);
  const [tv, films, extra] = cardGroups(outline.note, "watch");
  const [show] = tv.entries;
  assert.equal(show.title, "Bad Monkey (2024–)");
  assert.equal(show.meta[0], "Apple TV");
  assert.equal(show.next.item.id, "second");
  assert.equal(show.next.status, "Releasing weekly");
  assert.equal(show.seasons[2].status, "Announced");
  assert.equal(show.notes[0].id, "source");
  assert.equal(tv.finished[0].title, "Lost");
  assert.deepEqual(films.entries.map(({ item }) => item.id), ["film"]);
  assert.equal(extra.entries[0].item.id, "extra");
  assert.equal(cardGroups(outline.note, "cards")[0].entries.length, 3);

  outline.setState([outline.byId.get("second")], "done");
  assert.equal(cardGroups(outline.note, "watch")[0].entries[0].next.item.id, "third");
});

test("adding and replacing a cover preserves the other text", () => {
  const original = "A series 🎬\nRegion: Austria\n";
  const first = "a".repeat(64);
  const second = "b".repeat(64);
  const apply = (text, { at, delete: count, insert }) => text.slice(0, at) + insert + text.slice(at + count);
  const added = apply(original, coverChange(original, first));
  assert.equal(coverHash(added), first);
  const withNotes = added + "\nRelease details";
  const replaced = apply(withNotes, coverChange(withNotes, second));
  assert.equal(coverHash(replaced), second);
  assert.equal(replaced, original + `\n![Cover](att:${second})\nRelease details`);
});

test("a season is watched, partly watched with its episodes, or unwatched", () => {
  const outline = new Outline([
    ["note", "", "Watch Tracker"],
    ["tv", "note", "TV series"],
    ["show", "tv", "Severance"],
    ["s1", "show", "Season 1 · 9 episodes", "done"],
    ["s2", "show", "Season 2 · 10 episodes", "open"],
    ["e1", "s2", "Episode 1", "done"],
    ["e2", "s2", "Episode 2", "done"],
    ["e3", "s2", "Episode 3", "open"],
    ["e4", "s2", "Episode 4", "open"],
    ["s3", "show", "Season 3 · 3 of 8 watched", "open"],
    ["s4", "show", "Season 4 · Announced", "open"],
  ], async () => []);
  const [show] = cardGroups(outline.note, "watch")[0].entries;
  const [s1, s2, s3, s4] = show.seasons;
  assert.equal(s1.watch, "watched");
  assert.deepEqual(s2.progress, { watched: 2, total: 4 });
  assert.equal(s2.watch, "partial");
  assert.equal(show.next.item.id, "s2");
  assert.deepEqual(s3.progress, { watched: 3, total: 8 });
  assert.equal(s3.watch, "partial");
  assert.equal(s4.watch, "unwatched");
  assert.equal(s4.progress, null);
  assert.equal(episodeProgress({ text: "Season 1 · watched 8/8", children: [] }).watched, 8);
  assert.equal(watchState({ state: "open" }, { watched: 8, total: 8 }), "watched");
});

test("a rating line is set, replaced and removed, and the other text stays", () => {
  const apply = (text, change) => (change ? text.slice(0, change.at) + change.insert + text.slice(change.at + change.delete) : text);
  const original = "A film (2024) · Netflix\nSeen with friends\n";
  assert.equal(rating(original), 0);
  const rated = apply(original, ratingChange(original, 4));
  assert.equal(rated, "A film (2024) · Netflix\nSeen with friends\nRating: 4/5\n");
  assert.equal(rating(rated), 4);
  assert.equal(detailText({ text: rated }), "A film (2024) · Netflix\nSeen with friends");
  const changed = apply(rated, ratingChange(rated, 2));
  assert.equal(rating(changed), 2);
  assert.equal(ratingChange(changed, 2), null);
  assert.equal(apply(changed, ratingChange(changed, 0)), original);
  assert.equal(ratingChange(original, 0), null);
  assert.equal(rating("Rating: 5/5"), 0, "the title line is no rating");
  assert.equal(rating("Book\nrating: 3 / 5"), 3);
});
