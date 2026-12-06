// The text of the start gate for each browser (F049).
import test from "node:test";
import assert from "node:assert/strict";
import { guide } from "../src/lib/gate.js";

const agents = {
  "Safari on iPhone and iPad": [
    ["Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1", 5],
    // An iPad says that it is a Mac, but a Mac has no touch screen.
    ["Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15", 5],
    // Chrome on iOS is WebKit and cannot install: the way is Safari.
    ["Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/151.0.0.0 Mobile/15E148 Safari/604.1", 5],
  ],
  Safari: [["Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15", 0]],
  Chrome: [
    ["Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Safari/537.36", 0],
    ["Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Safari/537.36", 0],
  ],
  "Chrome on Android": [["Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Mobile Safari/537.36", 5]],
  "Microsoft Edge": [["Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/151.0.0.0 Safari/537.36 Edg/151.0.0.0", 0]],
  Firefox: [["Mozilla/5.0 (X11; Linux x86_64; rv:159.0) Gecko/20100101 Firefox/159.0", 0]],
  "Firefox on Android": [["Mozilla/5.0 (Android 15; Mobile; rv:159.0) Gecko/159.0 Firefox/159.0", 5]],
  "this browser": [["SomeBrowser/1.0", 0]],
};

for (const [browser, list] of Object.entries(agents)) {
  test(browser, () => {
    for (const [agent, touch] of list) {
      const g = guide(agent, touch);
      assert.equal(g.browser, browser, agent);
      assert.ok(g.steps.length >= 1 && g.steps.every((s) => s.endsWith(".")));
    }
  });
}
