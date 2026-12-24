// The page and its files stay on the device, so the app also opens without a connection and can say that the server is out of reach. Figures are never kept.
const PAGE = "page", FILES = "files";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (event.request.method !== "GET" || url.origin !== location.origin) return;
  if (event.request.mode === "navigate" && url.pathname === "/") event.respondWith(page(event.request));
  else if (/^\/(assets|kat|icons)\//.test(url.pathname)) event.respondWith(file(event.request));
});

async function page(request) {
  const kept = await caches.open(PAGE), before = await kept.match("/");
  if (!before) return renew(request, kept);
  try {
    // A proxy in front of a server that is down keeps one waiting for half a minute.
    return await renew(new Request(request, { signal: AbortSignal.timeout(4000) }), kept, await before.clone().text());
  } catch {
    return before;
  }
}

async function renew(request, kept, before) {
  const fresh = await fetch(request);
  if (before && !fresh.ok) throw fresh;
  if (fresh.ok) {
    // Another build has other files.
    if (before && before !== await fresh.clone().text()) await caches.delete(FILES);
    await kept.put("/", fresh.clone());
  }
  return fresh;
}

async function file(request) {
  const kept = await caches.open(FILES);
  const known = await kept.match(request);
  if (known) return known;
  const fresh = await fetch(request);
  if (fresh.ok) await kept.put(request, fresh.clone());
  return fresh;
}

self.addEventListener("push", (event) => {
  const { title, body, link } = event.data.json();
  event.waitUntil(self.registration.showNotification(title, { body, icon: "/icons/icon-192.png", data: link }));
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  event.waitUntil(show(event.notification.data ?? "/"));
});

async function show(link) {
  const [open] = await self.clients.matchAll({ type: "window" });
  if (!open) return self.clients.openWindow(link);
  await open.navigate(link);
  return open.focus();
}
