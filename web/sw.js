// Plays offline: everything comes from the network while there is one, so a
// refresh always gets the latest build, and from the cache when there isn't.
// The cache keeps the last page and wasm fetched, without the query that
// versions the wasm, so there's one of each.
const CACHE = 'starcube';

// Where something is kept: a page by the start page, the rest without its
// query.
function key(request) {
  if (request.mode === 'navigate') return new URL('./', self.registration.scope).href;
  const url = new URL(request.url);
  url.search = '';
  return url.href;
}

// From the network, by its URL: a page's request can't be fetched with other
// options.
async function fresh(url, as) {
  // Past the browser's own cache too, which may hold an older page.
  const response = await fetch(url, { cache: 'no-cache' });
  if (response.ok) {
    const cache = await caches.open(CACHE);
    await cache.put(as, response.clone());
  }
  return response;
}

self.addEventListener('install', event => {
  // The page has loaded already by now: fetch it and the wasm once more.
  const scope = self.registration.scope;
  const start = new URL('./', scope).href, wasm = new URL('web.wasm', scope).href;
  event.waitUntil(Promise.all([fresh(start, start), fresh(wasm, wasm)]).then(() => self.skipWaiting()));
});

// Caches by other names, like the game's old one, go.
self.addEventListener('activate', event => event.waitUntil(
  caches.keys()
    .then(names => Promise.all(names.filter(name => name !== CACHE).map(name => caches.delete(name))))
    .then(() => self.clients.claim())
));

self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET' || new URL(request.url).origin !== location.origin) return;
  const as = key(request);
  event.respondWith(fresh(request.url, as).catch(async () => (await caches.match(as)) ?? Response.error()));
});
