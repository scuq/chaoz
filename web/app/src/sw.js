// The service worker of the web client (ADR-034): it keeps the files of the client, so that the
// client starts with no network. scripts/finish.mjs puts the list of the files and the name of
// the build in the place of the two constants. It never keeps an answer of the API.
const BUILD = "__BUILD__";
const FILES = ["__FILES__"];
const CACHE = `chaoz-app-${BUILD}`;

self.addEventListener("install", (e) => {
  // All files or none: a start with no network needs each of them.
  e.waitUntil(
    caches
      .open(CACHE)
      .then((c) => c.addAll(FILES.map((f) => new Request(f, { cache: "reload" }))))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (e) => {
  e.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k.startsWith("chaoz-app-") && k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== "GET" || url.origin !== location.origin || !url.pathname.startsWith("/app/")) return;
  // The page itself has one address in the cache, with each query.
  const key = e.request.mode === "navigate" ? "/app/" : url.pathname;
  e.respondWith(caches.open(CACHE).then((c) => c.match(key)).then((hit) => hit || fetch(e.request)));
});
