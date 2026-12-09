// Calmate service worker: the app shell works offline; the API never comes from cache.
// Hashed build files, the font, the cutout model and WASM are immutable: cache-first.
// Built on its own to /sw.js (vite.config.ts) and type-checked with tsconfig.sw.json.
/// <reference lib="webworker" />
declare const self: ServiceWorkerGlobalScope;
export {};

const CACHE = 'calmate-v2'; // 'calmate-ai' (dish.ts: the 90 MB dish model) is kept across versions
// This build's hashed files (filled in by vite.config.ts). Older ones are dropped on activate,
// so the cache doesn't grow with every deploy (the ONNX runtimes alone are 15–29 MB each).
const ASSETS = new Set('__CALMATE_ASSETS__'.split(','));

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(['/', '/manifest.webmanifest', '/fonts/calmate-pen.woff2'])));
  self.skipWaiting();
});

self.addEventListener('activate', (e) => {
  e.waitUntil((async () => {
    await Promise.all((await caches.keys()).filter((k) => k !== CACHE && k !== 'calmate-ai').map((k) => caches.delete(k)));
    if ([...ASSETS].some((p) => p.startsWith('/assets/'))) { // a dev build has no list: keep everything
      const c = await caches.open(CACHE);
      for (const r of await c.keys()) {
        const p = new URL(r.url).pathname;
        if (p.startsWith('/assets/') && !ASSETS.has(p)) await c.delete(r);
      }
    }
    await self.clients.claim();
  })());
});

const immutable = (p: string) => p.startsWith('/assets/') || p.startsWith('/fonts/') || p.startsWith('/models/');

self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin || url.pathname.startsWith('/api/')) return;
  if (immutable(url.pathname)) {
    e.respondWith(caches.match(e.request).then((hit) => hit || fetch(e.request).then((r) => {
      if (r.ok) {
        const copy = r.clone();
        caches.open(CACHE).then((c) => c.put(e.request, copy));
      }
      return r;
    })));
    return;
  }
  // Pages: network first so updates arrive, cached shell when offline.
  if (e.request.mode === 'navigate') {
    e.respondWith(fetch(e.request).then((r) => {
      const copy = r.clone();
      caches.open(CACHE).then((c) => c.put('/', copy));
      return r;
    }).catch(async () => (await caches.match('/')) ?? Response.error()));
  }
});

// Web Push from the server: { title, body, url, tag }.
self.addEventListener('push', (e) => {
  const m: { title?: string; body?: string; url?: string; tag?: string } = e.data?.json() || {};
  e.waitUntil((async () => {
    await self.registration.showNotification(m.title || 'calmate', {
      body: m.body, tag: m.tag, data: { url: m.url || '#/' }, icon: '/icon-192.png', badge: '/icon-192.png',
    });
    // An open app refreshes itself (main.ts).
    for (const c of await self.clients.matchAll({ type: 'window' })) c.postMessage({ type: 'push' });
  })());
});

self.addEventListener('notificationclick', (e) => {
  e.notification.close();
  const url = new URL('/' + (e.notification.data?.url || '#/'), location.origin).href;
  e.waitUntil((async () => {
    const [c] = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
    if (c) {
      await c.focus();
      return typeof c.navigate === 'function' ? c.navigate(url) : null; // older Safari lacks it
    }
    return self.clients.openWindow(url);
  })());
});
