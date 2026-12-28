/**
 * Keeps the whole app on the device, so that it opens without a connection.
 *
 * The build puts a hash of all files in place of __VERSION__. A new version is
 * fetched as a whole, and takes over once the app has been closed, so files of
 * two versions never run together.
 */

const PREFIX = "gymlang-";
const CACHE = `${PREFIX}__VERSION__`;
const FILES = [
  "./",
  "style.css",
  "app.js",
  "sessions.js",
  "dictation.js",
  "gymlang/gymlang.js",
  "gymlang/gymlang_bg.wasm",
  "example.workout",
  "manifest.webmanifest",
  "icon.svg",
  "icon-180.png",
  "icon-192.png",
  "icon-512.png",
];

self.addEventListener("install", (event) => {
  // `reload` goes past the HTTP cache, which could still hold older files.
  const requests = FILES.map((file) => new Request(file, { cache: "reload" }));
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(requests)));
});

self.addEventListener("activate", (event) => {
  const removeOld = async () => {
    const names = await caches.keys();
    const old = names.filter((name) => name.startsWith(PREFIX) && name !== CACHE);
    await Promise.all(old.map((name) => caches.delete(name)));
  };
  event.waitUntil(removeOld());
});

self.addEventListener("fetch", (event) => {
  const { request } = event;
  if (request.method !== "GET") return;
  const respond = async () => {
    const cache = await caches.open(CACHE);
    const page = request.mode === "navigate" ? "./" : request;
    return (await cache.match(page, { ignoreSearch: true })) ?? fetch(request);
  };
  event.respondWith(respond());
});
