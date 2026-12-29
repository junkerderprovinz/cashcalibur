// The page and its files stay on the device, so the app also opens without a connection and can say that the server is out of reach. Figures are never kept.
const PAGE = "page", FILES = "files";

self.addEventListener("install", (event) => {
  self.skipWaiting();
  // The page that brings this worker along was loaded past it, so it is fetched again to be kept.
  event.waitUntil(stock().catch(() => undefined));
});
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (event.request.method !== "GET" || url.origin !== location.origin) return;
  if (event.request.mode === "navigate" && url.pathname === "/") event.respondWith(page(event.request));
  // The parts of a figure pass by. Writing hundreds of small files down holds up everything read meanwhile, and without the server nobody can save a figure anyway.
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

async function stock() {
  const kept = await caches.open(PAGE), before = await kept.match("/");
  const page = await (await renew("/", kept, await before?.text())).text();
  await Promise.all((page.match(/\/assets\/[^"]+/g) ?? []).map((name) => file(new Request(name))));
}

/** A proxy may ask for a sign-in of its own under the address of the app. That goes to the browser and is never kept. */
const ours = (answer) => answer.ok && answer.headers.has("x-cashcalibur");

async function renew(request, kept, before) {
  const fresh = await fetch(request);
  if (before && fresh.status >= 500) throw fresh;
  if (ours(fresh)) {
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
  if (ours(fresh)) await kept.put(request, fresh.clone());
  return fresh;
}

const day = (iso) => new Intl.DateTimeFormat("de-DE", { day: "numeric", month: "long" }).format(new Date(`${iso.slice(0, 10)}T12:00:00`));
const month = (ym) => new Intl.DateTimeFormat("de-DE", { month: "long" }).format(new Date(`${ym}-01T12:00:00`));
const money = (cents, currency = "EUR") => new Intl.NumberFormat("de-DE", { style: "currency", currency }).format(cents / 100);

/** What each message says and the page it leads to. */
const NEWS = {
  low: (v) => ["Das Geld wird knapp", `Bis zum ${day(v.until)} fehlen dir voraussichtlich ${money(-v.left, v.currency)}.`, "uebersicht"],
  limit: (v) => [`Limit für ${v.category} erreicht`, `Du hast diesen Monat ${money(v.spent, v.currency)} von ${money(v.limit, v.currency)} ausgegeben.`, `auswertung/${encodeURIComponent(v.category)}`],
  price: (v) => [`${v.contract} ist teurer geworden`, `Du zahlst jetzt ${money(v.amount, v.currency)} statt ${money(v.before, v.currency)}.`, "vertraege"],
  access: (v) => ["Bankzugriff läuft ab", `Der Zugriff auf ${v.bank} gilt bis zum ${day(v.until)}. Danach musst du die Bank neu verbinden.`, "vermoegen"],
  remind: (v) => [`${v.contract} kündigen?`, v.by ? `Bis zum ${day(v.by)} kannst du noch kündigen.` : "Du wolltest daran erinnert werden.", "vertraege"],
  guarantee: (v) => ["Eine Garantie läuft bald ab", `Auf ${v.name} hast du nur noch bis zum ${day(v.until)} Garantie.`, "buchungen"],
  pot: (v) => ["Neu in der gemeinsamen Kasse", `${v.name}: ${v.by} hat ${money(v.amount, v.currency)} bezahlt, dein Anteil ist ${money(v.mine, v.currency)}.`, "kasse"],
  review: (v) => ["Dein Monatsrückblick ist da", `So lief dein ${month(v.month)}.`, `uebersicht/${v.month}`],
};

self.addEventListener("push", (event) => {
  const { code, tag, values } = event.data.json();
  const [title, body, page] = NEWS[code](values);
  event.waitUntil(self.registration.showNotification(title, { body, tag, icon: "/icons/icon-192.png", data: `/#/${page}` }));
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  event.waitUntil(show(event.notification.data ?? "/"));
});

async function show(link) {
  const [, month] = link.match(/^\/#\/uebersicht\/(.+)/) ?? [];
  // The page asks the AI for a review right away, so it has to know that a message was tapped and no website has sent the user here.
  if (month) await caches.open("tapped").then((notes) => notes.put(`/${month}`, new Response())).catch(() => undefined);
  const [open] = await self.clients.matchAll({ type: "window" });
  if (!open) return self.clients.openWindow(link);
  await open.navigate(link);
  return open.focus();
}
