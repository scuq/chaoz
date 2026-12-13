// Links (F096): links of a line, web addresses, a short text, and the paste of an address.
import { test } from "node:test";
import assert from "node:assert/strict";
import { shortUrl, markdownLinks, bareUrls, linkAt, pastedUrl, pasteLink, openable } from "../src/lib/links.js";

const amazon = "https://www.amazon.de/-/en/YU-YUSING-Floating-Shelves-Gaming/dp/B0HDSFW8L5/ref=sr_1_7?crid=L7F66J3O7NS7";

test("links: a short text has no scheme, no www, and ends with … if it is long", () => {
  assert.equal(shortUrl("https://example.org/"), "example.org");
  assert.equal(shortUrl("http://www.example.org/a"), "example.org/a");
  assert.equal(shortUrl(amazon), "amazon.de/-/en/YU-YUSING-Floating…");
  assert.ok(shortUrl(amazon).length <= 41);
  assert.equal(shortUrl("mailto:a@b.org"), "a@b.org");
});

test("links: the links of a line, and an image is no link", () => {
  const line = "see [the docs](https://a.org/x) and ![pic](att:abc) and [b](https://b.org)";
  const l = markdownLinks(line);
  assert.equal(l.length, 2);
  assert.deepEqual([l[0].url, line.slice(l[0].textFrom, l[0].textTo), line.slice(l[0].urlFrom, l[0].urlTo)], ["https://a.org/x", "the docs", "https://a.org/x"]);
  assert.equal(line.slice(l[1].from, l[1].to), "[b](https://b.org)");
});

test("links: bare web addresses, not in a link, without the mark of the sentence", () => {
  const line = "go to https://a.org/x?y=1. Or [z](https://z.org), or <https://c.org>";
  assert.deepEqual(bareUrls(line).map((u) => u.url), ["https://a.org/x?y=1"]);
});

test("links: the link at a place", () => {
  const line = "a [docs](https://a.org) b https://b.org c";
  assert.equal(linkAt(line, 4).url, "https://a.org");
  assert.equal(linkAt(line, line.indexOf("b.org")).url, "https://b.org");
  assert.equal(linkAt(line, 0), null);
  assert.ok(openable("https://a.org") && openable("mailto:a@b.org") && !openable("att:abc") && !openable("javascript:alert(1)"));
});

test("links: a paste of an address makes a link with a short text or the selected text", () => {
  assert.equal(pastedUrl(`  ${amazon}\n`), amazon);
  assert.equal(pastedUrl("two words"), null);
  assert.equal(pastedUrl("https://a.org and more"), null);
  assert.equal(pasteLink("buy ", "", amazon), `[amazon.de/-/en/YU-YUSING-Floating…](${amazon})`);
  assert.equal(pasteLink("buy ", "the [shelf]", "https://a.org"), "[the shelf](https://a.org)");
  // In the address of a link, and in a code span, the paste stays as it is.
  assert.equal(pasteLink("[x](", "", "https://a.org"), null);
  assert.equal(pasteLink("run `curl ", "", "https://a.org"), null);
});
