/// <reference types="@sveltejs/kit" />
/// <reference no-default-lib="true"/>
/// <reference lib="esnext" />
/// <reference lib="webworker" />
import { build, files, version } from '$service-worker';

const sw = self as unknown as ServiceWorkerGlobalScope;
const CACHE = 'kokogram-shell-' + version;
// Only the app shell and its hashed assets are cached. API and WebSocket traffic never touch the cache.
const SHELL = ['/app/', ...build, ...files.filter((f) => !f.endsWith('.json'))];

sw.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(SHELL)));
});

sw.addEventListener('activate', (e) => {
  e.waitUntil(
    (async () => {
      for (const k of await caches.keys()) if (k !== CACHE) await caches.delete(k);
      await sw.clients.claim();
    })(),
  );
});

sw.addEventListener('fetch', (e) => {
  const r = e.request;
  const u = new URL(r.url);
  if (r.method !== 'GET' || u.origin !== sw.location.origin) return;
  const nav = r.mode === 'navigate' && (u.pathname === '/app' || u.pathname.startsWith('/app/'));
  if (!nav && !SHELL.includes(u.pathname)) return;
  e.respondWith(
    (async () => {
      const c = await caches.open(CACHE);
      const hit = await c.match(nav ? '/app/' : r);
      if (hit) return hit;
      try {
        return await fetch(r);
      } catch {
        return Response.error();
      }
    })(),
  );
});

// The push payload says only that something arrived. The notification never names a sender or shows text.
sw.addEventListener('push', (e) => {
  e.waitUntil(
    (async () => {
      const open = await sw.clients.matchAll({ type: 'window', includeUncontrolled: true });
      if (open.some((c) => c.visibilityState === 'visible')) return;
      await sw.registration.showNotification('Kokogram', { body: 'New message', icon: '/icon-192.png', tag: 'kokogram-new' });
    })(),
  );
});

sw.addEventListener('notificationclick', (e) => {
  e.notification.close();
  e.waitUntil(
    (async () => {
      const open = await sw.clients.matchAll({ type: 'window', includeUncontrolled: true });
      if (open[0]) await open[0].focus();
      else await sw.clients.openWindow('/app/');
    })(),
  );
});
