import { beforeEach, expect, test, vi } from "vitest";
import worker from "../public/sw.js?raw";

const HOME = "https://coin.example";
const ours = (body: string) => new Response(body, { headers: { "x-cashcalibur": "app" } });
const theirs = (body: string, status = 200) => new Response(body, { status });
const away = () => { throw new TypeError("no network"); };
const PAGE = '<script type="module" src="/assets/index-a1.js"></script><link href="/assets/index-b2.css">';

type Told = { waitUntil: (work: Promise<unknown>) => void; respondWith: (answer: Promise<Response>) => void } & Record<string, unknown>;
let heard: Record<string, (event: Told) => void>;
let shelves: Map<string, Map<string, Response>>;
const clients = { matchAll: async () => [], openWindow: async (_: string) => {} };
const registration = { showNotification: (..._: unknown[]) => {} };
let network: (path: string) => Response;

/** Node knows no request without a host and none that opens a page. */
class Asked {
  url: string;
  constructor(to: string | Asked) { this.url = typeof to === "string" ? HOME + to : to.url; }
}
const pathOf = (r: Asked | string) => new URL(new Asked(r).url).pathname;
beforeEach(async () => {
  heard = {};
  shelves = new Map();
  const caches = {
    open: async (name: string) => {
      const shelf = shelves.get(name) ?? shelves.set(name, new Map()).get(name)!;
      return { match: async (r: Asked | string) => shelf.get(pathOf(r))?.clone(), put: async (r: Asked | string, a: Response) => { shelf.set(pathOf(r), a); } };
    },
    delete: async (name: string) => shelves.delete(name),
  };
  const self = { addEventListener: (what: string, f: (typeof heard)[string]) => { heard[what] = f; }, skipWaiting: () => {}, clients, registration };
  const scope = { self, caches, location: { origin: HOME }, fetch: async (r: Asked | string) => network(pathOf(r)), Request: Asked };
  new Function(...Object.keys(scope), worker)(...Object.values(scope));
  network = (path) => ours(path === "/" ? PAGE : path);
  await tell("install");
});
async function tell(what: string, more: object = {}) {
  let work: Promise<unknown> = Promise.resolve();
  heard[what]({ waitUntil: (w) => { work = w; }, respondWith: (a) => { work = a; }, ...more });
  return work;
}
const open = (path = "/") => tell("fetch", { request: { method: "GET", url: HOME + path, mode: path === "/" ? "navigate" : "cors" } }) as Promise<Response>;
const visit = async (path = "/") => (await open(path)).text();

test("the app opens without a network after a single visit", async () => {
  network = away;
  expect(await visit()).toBe(PAGE);
  expect(await visit("/assets/index-a1.js")).toBe("/assets/index-a1.js");
  expect(await visit("/assets/index-b2.css")).toBe("/assets/index-b2.css");
});

test("an install without a network still goes through", async () => {
  network = away;
  await expect(tell("install")).resolves.toBeUndefined();
});

test.each([401, 403])("a sign-in in front of the server that answers %i is shown and not kept", async (status) => {
  network = () => theirs("Anmeldung", status);
  expect(await visit()).toBe("Anmeldung");
  network = away;
  expect(await visit()).toBe(PAGE);
});

test("the way to a sign-in elsewhere is left to the browser", async () => {
  const elsewhere = { type: "opaqueredirect", ok: false, status: 0, headers: new Headers() } as Response;
  network = () => elsewhere;
  expect(await open()).toBe(elsewhere);
});

test("a foreign page that calls itself fine takes nothing away", async () => {
  network = () => theirs("Anmeldung");
  expect(await visit()).toBe("Anmeldung");
  expect(await visit("/assets/other.js")).toBe("Anmeldung");
  network = away;
  expect(await visit()).toBe(PAGE);
  expect(await visit("/assets/index-a1.js")).toBe("/assets/index-a1.js");
  await expect(visit("/assets/other.js")).rejects.toThrow();
});

test.each([502, 504])("a proxy that answers %i for a dead server leaves the kept page", async (status) => {
  network = () => theirs("Bad Gateway", status);
  expect(await visit()).toBe(PAGE);
});

test("another build takes the place of the kept one", async () => {
  network = (path) => ours(path === "/" ? "neu" : path);
  expect(await visit()).toBe("neu");
  network = away;
  expect(await visit()).toBe("neu");
  await expect(visit("/assets/index-a1.js")).rejects.toThrow();
});

test("the message about a review leads to its month", async () => {
  const shown = vi.fn();
  registration.showNotification = shown;
  await tell("push", { data: { json: () => ({ code: "review", tag: "review", values: { month: "2026-12" } }) } });
  expect(shown.mock.calls[0][1].data).toBe("/#/uebersicht/2026-12");
});

test("a tapped message about a review leaves a note for the page", async () => {
  const opened: string[] = [];
  clients.openWindow = async (link) => { opened.push(link); };
  const tapped = (data: string) => tell("notificationclick", { notification: { close: () => {}, data } });
  await tapped("/#/kasse");
  expect(shelves.has("tapped")).toBe(false);
  await tapped("/#/uebersicht/2026-12");
  expect([...shelves.get("tapped")!.keys()]).toEqual(["/2026-12"]);
  expect(opened).toEqual(["/#/kasse", "/#/uebersicht/2026-12"]);
});

test("the message about a common expense names the own share and leads to the pot", async () => {
  const shown = vi.fn();
  registration.showNotification = shown;
  await tell("push", { data: { json: () => ({ code: "pot", tag: "pot:4", values: { by: "Mara", name: "Markthalle Süd", mine: 1200, amount: 6000, currency: "EUR" } }) } });
  const [title, { body, data }] = shown.mock.calls[0];
  expect([title, body.replace(/\u00a0/g, " "), data]).toEqual(["Neu in der gemeinsamen Kasse", "Markthalle Süd: Mara hat 60,00 € bezahlt, dein Anteil ist 12,00 €.", "/#/kasse"]);
});

test("the message about a guarantee names what was bought and the last day", async () => {
  const shown = vi.fn();
  registration.showNotification = shown;
  await tell("push", { data: { json: () => ({ code: "guarantee", tag: "guarantee:4", values: { name: "Kaffeemaschine", until: "2027-01-22" } }) } });
  const [title, { body, data }] = shown.mock.calls[0];
  expect([title, body, data]).toEqual(["Eine Garantie läuft bald ab", "Auf Kaffeemaschine hast du nur noch bis zum 22. Januar Garantie.", "/#/buchungen"]);
});

test("the pictures of the categories stay on the device, the parts of a figure pass by", async () => {
  await visit("/kat/weich-herz.webp");
  network = away;
  expect(await visit("/kat/weich-herz.webp")).toBe("/kat/weich-herz.webp");
  expect(await open("/figure/hair-short.webp")).toBeUndefined();
});

async function noticeOf(code: string, values: object) {
  const shown = vi.fn();
  registration.showNotification = shown;
  await tell("push", { data: { json: () => ({ code, tag: code, values }) } });
  const [title, { body, data }] = shown.mock.calls[0];
  return [title, body.replace(/\u00a0/g, " "), data];
}
const LIMIT = { category: "Lebensmittel", spent: 41250, limit: 40000, currency: "EUR" };

test("a message comes in the language the page has chosen", async () => {
  shelves.set("language", new Map([["/", Response.json({ language: "en", names: { Lebensmittel: "Groceries" } })]]));
  expect(await noticeOf("limit", LIMIT)).toEqual(["Limit for Groceries reached", "You've spent €412.50 of €400.00 this month.", "/#/auswertung/Lebensmittel"]);
  expect(await noticeOf("guarantee", { name: "Kettle", until: "2027-01-22" })).toEqual(["A warranty expires soon", "Kettle is under warranty only until 22 January.", "/#/buchungen"]);
});

test("a message follows the browser until a page has said its language", async () => {
  expect((await noticeOf("limit", LIMIT))[0]).toBe("Limit für Lebensmittel erreicht");
  vi.stubGlobal("navigator", { language: "fr-FR" });
  expect((await noticeOf("limit", LIMIT))[0]).toBe("Limit for Lebensmittel reached");
  vi.unstubAllGlobals();
});
