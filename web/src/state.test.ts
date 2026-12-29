import { createEffect, createRoot, onCleanup } from "solid-js";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
let changed: (e: { key: string; newValue: string }) => void;
vi.stubGlobal("addEventListener", (_: string, heard: typeof changed) => { changed = heard; });
const { act, arrange, enter, followTabs, forget, set, signOut, state, sync } = await import("./state.ts");
const { fetchNow, prefer } = await import("./store.ts");

const OWNER = answer({ rev: 26, bookings: [booking("1", "Markt")], backups: { carry: false } });
const MARA = { person: { id: "2", name: "Mara", owner: false } };
let asked: string[];
/** Lets the server answer by hand, one request after the other. */
let waiting: ((r: Response) => void)[];
const give = async (body: object, status = 200) => { waiting.shift()!(Response.json(body, { status })); await new Promise((go) => setTimeout(go)); };
/** Answers each path in its own way. */
const serve = (say: (what: string) => Response | Promise<Response>) => vi.stubGlobal("fetch", async (url: string, init: RequestInit = {}) => { const what = `${init.method ?? "GET"} ${url}`; asked.push(what); return say(what); });
const names = () => state.bookings.map((b) => b.name);

beforeEach(async () => {
  asked = [];
  waiting = [];
  serve(() => Response.json(OWNER));
  await enter();
  set({ chat: [{ who: "me", q: "Reicht das Geld?" }], filter: { category: "Freizeit" }, find: "Kino", picked: ["1"], sheet: { kind: "add" }, readings: { "1": { total: 1, day: null, shop: null, place: null, items: [], complete: true } } });
  asked = [];
  serve(() => new Promise((go) => { waiting.push(go); }));
});
afterEach(() => { vi.useRealTimers(); forget(); });

const untouched = () => expect([state.chat, state.filter, state.find, state.picked, state.sheet, state.readings]).toEqual([[], {}, "", [], null, {}]);

test("whoever signs in while an older request is under way gets everything", async () => {
  void sync();
  const entered = enter();
  await give({ ...OWNER, full: false, bookings: [] });
  expect(names()).toEqual([]);
  await give({ ...OWNER, rev: 27, bookings: [booking("1", "Markt"), booking("2", "Kiosk")] });
  await entered;
  expect(asked).toEqual(["GET /api/state?since=26", "GET /api/state?since=0"]);
  expect(names()).toEqual(["Kiosk", "Markt"]);
});

test("an answer for the person before that comes late changes nothing", async () => {
  void sync();
  const entered = enter();
  const late = waiting.shift()!;
  await give(answer({ ...MARA, rev: 27 }));
  await give(answer({ ...MARA, rev: 27 }));
  await entered;
  late(Response.json(OWNER));
  await new Promise((go) => setTimeout(go));
  expect([state.stage, state.person.name, names()]).toEqual(["ready", "Mara", []]);
});

test("the next person finds nothing of the one before", async () => {
  const entered = enter();
  await give(answer({ ...MARA, rev: 27 }));
  await give(answer({ ...MARA, rev: 27 }));
  await entered;
  untouched();
  expect([state.stage, state.person.name, state.backups]).toEqual(["ready", "Mara", undefined]);
});

test("whoever signs in again goes on where they were", async () => {
  const entered = enter();
  await give(OWNER);
  await entered;
  expect([state.find, state.chat.length, state.backups]).toEqual(["Kino", 1, { carry: false }]);
});

test("a tab that slept through a change of person starts over", async () => {
  void sync();
  await give(answer({ ...MARA, rev: 30, full: false, bookings: [booking("9", "Bäcker")] }));
  untouched();
  expect([names(), state.stage]).toEqual([[], "loading"]);
  await give(answer({ ...MARA, rev: 30, bookings: [booking("9", "Bäcker")] }));
  expect(asked).toEqual(["GET /api/state?since=26", "GET /api/state?since=0"]);
  expect(names()).toEqual(["Bäcker"]);
});

test("a window that closes with a change of person saves nothing for the next one", async () => {
  const close = createRoot((dispose) => {
    createEffect(() => { if (state.stage === "ready") onCleanup(() => void prefer({ me: { name: "Kim", street: "Lindenweg 5", town: "" } })); });
    return dispose;
  });
  void sync();
  await give(answer({ ...MARA, rev: 30, full: false }));
  expect(asked).toEqual(["GET /api/state?since=26", "GET /api/state?since=0"]);
  await give(answer({ ...MARA, rev: 30 }));
  expect([state.stage, state.me.name, state.toast]).toEqual(["ready", "", null]);
  serve(() => Response.json({}));
  close();
});

test("an arrangement that fails after a change of person does not come back", async () => {
  const arranged = arrange({ hidden: ["ki"] }).catch(() => undefined);
  const entered = enter();
  await give({ error: "signed_out" }, 403);
  await arranged;
  await give(answer({ ...MARA, prefs: { hidden: ["offen"] } }));
  await give(answer({ ...MARA, prefs: { hidden: ["offen"] } }));
  await entered;
  expect(state.hidden).toEqual(["offen"]);
});

test("signing out leaves nothing behind", async () => {
  const out = signOut();
  untouched();
  expect([names(), state.stage]).toEqual([[], "loading"]);
  await give({});
  serve(() => Response.json({ error: "signed_out" }, { status: 401 }));
  await give({ error: "signed_out" }, 401);
  expect(await out).toBe(true);
  expect(state.stage).toBe("locked");
});

test("signing out holds until the server is back, and shows nothing before", async () => {
  let there = false;
  const stages: string[] = [];
  serve((what) => {
    if (!there) return Response.error();
    stages.push(state.stage);
    return what.endsWith("/logout") ? Response.json({}) : Response.json({ error: "signed_out" }, { status: 401 });
  });
  expect(await signOut()).toBe(false);
  expect(asked).toEqual(["POST /api/signin/v1/logout"]);
  there = true;
  asked = [];
  await sync();
  expect(asked.slice(0, 2)).toEqual(["POST /api/signin/v1/logout", "GET /api/state?since=0"]);
  expect([...new Set(stages), state.stage]).toEqual(["offline", "locked"]);
});

test("a sum that is too large is refused before it goes out", async () => {
  await expect(act({ do: "addBooking", amount: 1e20 })).rejects.toMatchObject({ code: "amount_too_large" });
  expect(asked).toEqual([]);
});

test("hiding the figures reaches the other tabs", () => {
  followTabs();
  changed({ key: "cashcalibur-hide", newValue: "true" });
  changed({ key: "cashcalibur-head", newValue: "kreis" });
  expect([state.hide, state.lock, state.head]).toEqual([true, false, "weg"]);
});

test("signing out reaches the other tabs, even while the server is out of reach", async () => {
  followTabs();
  serve(() => Response.error());
  localStorage.setItem("cashcalibur-leaving", "true");
  changed({ key: "cashcalibur-leaving", newValue: "true" });
  untouched();
  expect([names(), state.person.id]).toEqual([[], ""]);
  await vi.waitFor(() => expect(state.stage).toBe("offline"));
});

test("a tab that missed a sign-out shows nothing once it asks again", async () => {
  serve(() => Response.error());
  localStorage.setItem("cashcalibur-leaving", "true");
  await sync();
  untouched();
  expect([names(), state.stage]).toEqual([[], "offline"]);
});

const bank = (more: object) => ({ name: "Sparhafen", via: "enable", until: null, synced: null, trouble: null, loading: false, ...more });
test.each([
  [{ trouble: "fetches_used" }, undefined, /erlaubt heute keinen weiteren Abruf/],
  [{ loading: true }, true, /Ältere Buchungen kommen noch/],
  [{}, true, /Alles auf dem neuesten Stand/],
])("fetching a bank that is %o afterwards says so", async (more, done, said) => {
  const fetched = fetchNow("Sparhafen");
  await give({ result: null, state: answer({ rev: 27, banks: [bank(more)] }) });
  expect(await fetched).toBe(done);
  expect(state.toast).toMatch(said);
});

test("the common pot goes when nobody else is left in it", async () => {
  void sync();
  await give(answer({ rev: 27, pot: { expenses: [{ id: "1", day: "2026-12-20", name: "Markt", amount: 6000, payer: "1", art: null, mine: 1200, with: [{ person: "2", amount: 4800 }] }], transfers: [{ from: "2", to: "1", amount: 4800 }], settlements: [] } }));
  expect([state.pot!.expenses[0].amount, state.pot!.expenses[0].mine, state.pot!.expenses[0].with, state.pot!.transfers[0].amount]).toEqual([60, 12, [{ person: "2", amount: 48 }], 48]);
  void sync();
  await give(answer({ rev: 28 }));
  expect(state.pot).toBeUndefined();
});

test("what stays in the common pot is not drawn again when something is settled", async () => {
  const pot = { expenses: [{ id: "1", day: "2026-12-20", name: "Markt", amount: 6000, payer: "1", art: null, mine: 1200 }], transfers: [{ from: "2", to: "1", amount: 4800 }], settlements: [] as object[] };
  void sync();
  await give(answer({ rev: 27, pot }));
  const before = state.pot!.expenses;
  void sync();
  await give(answer({ rev: 28, pot: { ...pot, transfers: [], settlements: [{ id: "1", from: "2", to: "1", amount: 4800, day: "2026-12-24" }] } }));
  expect(state.pot!.settlements).toHaveLength(1);
  expect(state.pot!.expenses).toBe(before);
});
