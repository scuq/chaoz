import assert from "node:assert/strict";
import { test } from "node:test";
import { Outline } from "../src/lib/outline.js";
import { cardGroups, coverChange, coverHash } from "../src/lib/cards.js";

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
