// Bohat Draw PWA Service Worker — network-first for app shell, cache-first for static fonts/icons/hashed WASM.
const CACHE_NAME = 'bohat-draw-pwa-v4';

self.addEventListener('install', (event) => {
  self.skipWaiting();
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) =>
      cache.addAll(['/manifest.webmanifest', '/icon-192.png', '/icon-512.png', '/favicon.svg']).catch(() => {})
    )
  );
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    ).then(() => self.clients.claim())
  );
});

self.addEventListener('fetch', (event) => {
  const req = event.request;
  if (req.method !== 'GET') return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin) return;
  // Never intercept API, OAuth, WebSocket, or Admin endpoints
  if (url.pathname.startsWith('/api/') || url.pathname.startsWith('/ws') || url.pathname.startsWith('/admin')) {
    return;
  }

  // Cache-first for static fonts, icons, and content-hashed WASM/JS bundles (never /sw.js)
  const isHashedBundle =
    url.pathname.endsWith('.wasm') ||
    (url.pathname.endsWith('.js') && url.pathname !== '/sw.js' && /-[0-9a-f]{8,}\.js$/i.test(url.pathname));
  if (
    isHashedBundle ||
    url.pathname.startsWith('/fonts/') ||
    url.pathname.endsWith('.png') ||
    url.pathname.endsWith('.svg')
  ) {
    event.respondWith(
      caches.match(req).then((cached) => {
        if (cached) return cached;
        return fetch(req).then((resp) => {
          if (resp && resp.ok) {
            const copy = resp.clone();
            caches.open(CACHE_NAME).then((c) => c.put(req, copy)).catch(() => {});
          }
          return resp;
        });
      })
    );
    return;
  }

  // Network-first for HTML / WASM / JS so deploys are always fresh, with offline cache fallback
  event.respondWith(
    fetch(req)
      .then((resp) => {
        if (resp && resp.ok && (url.pathname === '/' || url.pathname.endsWith('.wasm') || url.pathname.endsWith('.js'))) {
          const copy = resp.clone();
          caches.open(CACHE_NAME).then((c) => c.put(req, copy)).catch(() => {});
        }
        return resp;
      })
      .catch(() => caches.match(req))
  );
});
