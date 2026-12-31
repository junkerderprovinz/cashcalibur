import { afterEach, describe, expect, test, vi } from "vitest";
import type { Said } from "./ki.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const state = await import("./state.ts");
const { readsOf } = await import("./fake-state.ts");
const calendar = await import("./calendar.ts");
const ki = await import("./ki.ts");
const { confided } = await import("./store.ts");
afterEach(() => state.forget());

type Line = [day: string, name: string, cents: number, category?: string];
let rev = 0;
let reply: object;
/** Fills the page the way the server does, in cents. */
async function fill(lines: Line[], more: object = {}) {
  const bookings = lines.map(([day, name, amount, category = null], i) => ({ id: String(i + 1), day, name, amount, category, account: "1" }));
  reply = {
    rev: ++rev, full: true, gone: [], today: "2026-12-24", currency: "EUR", person: { id: "1", name: "", owner: true }, bookings, prefs: {}, ki: {},
    accounts: [{ id: "1", name: "Girokonto", bank: "Von Hand", kind: "giro", balance: 100000 }], banks: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], worth: [], people: [], locked: false,
    categories: [{ name: "Lebensmittel", art: null, hue: 1, limit: null, subs: [] }, { name: "Einkommen", kind: "in", art: null, hue: 3, limit: null, subs: [] }],
    ...more,
  };
  vi.stubGlobal("fetch", async () => Response.json(reply));
  await state.sync();
}
const text = (s: string) => s.replaceAll("\u00a0", " ");
const FROM = { bookings: 1, contracts: 0, since: null };

describe("the first month", () => {
  test("does not count as usual when it began in the middle", async () => {
    await fill([["2026-10-20", "Markt", -1000], ["2026-11-05", "Markt", -1000]]);
    expect(calendar.isPartial("2026-10")).toBe(true);
    expect(calendar.finished()).toEqual(["2026-11"]);
  });
  test("counts when it was recorded from its first days on", async () => {
    await fill([["2026-10-02", "Markt", -1000]]);
    expect(calendar.isPartial("2026-10")).toBe(false);
    expect(calendar.finished()).toEqual(["2026-10", "2026-11"]);
  });
});

describe("an answer", () => {
  test("names where it comes from in the singular and the plural", () => {
    expect(ki.told({ text: "Ja.", rows: [], from: FROM }).from).toBe("Aus 1 Buchung");
    expect(ki.told({ text: "Ja.", rows: [], from: { bookings: 12, contracts: 1, since: "2025-11" } }).from).toMatch(/^Aus 12 Buchungen und 1 Vertrag seit November/);
  });
  test("tells the months of one category apart by the month", () => {
    const row = (month: string) => ({ kind: "month" as const, name: "Lebensmittel", amount: 312, category: "Lebensmittel", month });
    const { rows } = ki.told({ text: "", rows: [row("2026-11"), row("2026-10")], from: FROM });
    expect(rows?.map((r) => r.name)).toEqual(["November", "Oktober"]);
  });
  test("asks for what is missing", () => {
    expect(ki.told({ rows: [], from: FROM, missing: "amount" } satisfies Said).text).toContain("Wie viel war es denn");
    expect(ki.told({ rows: [], from: FROM, missing: "account" } satisfies Said).text).toContain("ein Konto, das du von Hand führst");
    expect(ki.told({ rows: [], from: FROM, missing: "day" } satisfies Said).text).toContain("Den Tag habe ich nicht verstanden.");
  });
  test("says since when a shop's sum counts, and leads to all of those months", async () => {
    await fill([["2026-10-02", "Rewe", -1000]]);
    const [row] = ki.told({ text: "", rows: [{ kind: "payee", name: "Rewe", amount: 312.5, category: "Lebensmittel", month: "2026-10" }], from: FROM }).rows!;
    expect(text(row.value)).toBe("312,50 € seit Oktober");
    expect([row.month, row.since]).toEqual([undefined, "2026-10"]);
  });
  test("calls an unnamed entry by what it is", () => {
    const entry = { name: null, amount: 30, account: "1", day: "2026-12-24" };
    expect(ki.told({ rows: [], from: FROM, entry }).entry?.name).toBe("Einnahme");
    expect(ki.told({ rows: [], from: FROM, entry: { ...entry, amount: -30 } }).entry?.name).toBe("Ausgabe");
  });
});

test("the examples name the currency the accounts are in", async () => {
  await fill([], { currency: "CHF" });
  expect(ki.questions()).toContain("Trag 12 CHF beim Bäcker ein");
  expect(ki.told({ rows: [], from: FROM, missing: "amount" }).text).toContain("„Trag 12 CHF beim Bäcker ein“");
});

describe("a dictated sentence", () => {
  test("becomes an order unless it is one", () => {
    expect(ki.asOrder("Buchhandlung 12 Euro")).toBe("Trag Buchhandlung 12 Euro ein");
    expect(ki.asOrder("Schreibwaren 5 Euro")).toBe("Trag Schreibwaren 5 Euro ein");
    for (const order of ["Trag 5 Euro beim Bäcker ein", "Bitte notiere 5 Euro für Kaffee", "schreib 5 Euro auf"]) expect(ki.asOrder(order)).toBe(order);
  });

  test("is an order in English as well", () => {
    for (const order of ["Add £12 at the bakery", "Please note £5 for coffee"]) expect(ki.asOrder(order)).toBe(order);
    expect(ki.asOrder("Notebook 5 pounds")).toBe("Trag Notebook 5 pounds ein");
  });
});

test("connecting an assistant switches on what is shown as on", async () => {
  await fill([], { ki: { notes: false } });
  const { connectKi } = await import("./store.ts");
  const answer = vi.fn(async (_path: string, _init: RequestInit) => Response.json({ result: null, state: reply }));
  vi.stubGlobal("fetch", answer);
  await connectKi({ service: "ollama", address: "http://ki-server:11434", model: "small" });
  const { command } = JSON.parse(answer.mock.calls[0][1].body as string);
  expect(command.patch).toEqual({ on: true, service: "ollama", address: "http://ki-server:11434", model: "small", ask: true, review: true, sort: true, notes: false, receipts: true, finds: true, saving: true, entry: true });
});

describe("the figures worked out without the assistant", () => {
  const usual: Line[] = [["2026-09-01", "Markt", -10000, "Lebensmittel"], ["2026-10-05", "Markt", -10000, "Lebensmittel"], ["2026-11-05", "Markt", -10000, "Lebensmittel"]];
  test("name the category that lies above the usual", async () => {
    await fill([...usual, ["2026-12-05", "Markt", -15000, "Lebensmittel"]]);
    const { text: said, rows } = ki.review("2026-12");
    expect(text(said)).toBe("Bis heute hast du im Dezember 150 € ausgegeben. Am meisten über dem Üblichen liegt Lebensmittel mit 50 €.");
    expect(rows).toMatchObject([{ name: "Lebensmittel", category: "Lebensmittel" }]);
    expect(text(ki.headline())).toContain("Mehr als sonst ging für Lebensmittel weg.");
  });
  test("include the income of a month that is over", async () => {
    await fill([...usual, ["2026-11-28", "Gehalt", 294000, "Einkommen"]]);
    expect(text(ki.review("2026-11").text)).toBe("Im November hast du 100 € ausgegeben und 2.940 € eingenommen. Keine Kategorie liegt nennenswert über dem Üblichen.");
  });
  test("ask for an account while there is none", async () => {
    await fill([], { accounts: [] });
    expect(ki.headline()).toBe("Dafür brauche ich erst ein Konto.");
  });
});

describe("finds", () => {
  test("point at the same payment twice on one day", async () => {
    await fill([["2026-12-05", "Kino", -1200], ["2026-12-05", "Kino", -1200], ["2026-12-06", "Kino", -1200]]);
    expect(ki.finds().map((f) => f.name)).toEqual(["Zweimal Kino?"]);
  });
  test("greet a new place only once a month is over", async () => {
    await fill([["2026-12-05", "Möbelhaus", -8000]]);
    expect(ki.finds()).toEqual([]);
    await fill([["2026-11-01", "Markt", -1000], ["2026-12-05", "Möbelhaus", -8000]]);
    expect(ki.finds().map((f) => f.name)).toEqual(["Zum ersten Mal Möbelhaus"]);
  });
  test("stay away once they were closed", async () => {
    await fill([["2026-12-05", "Kino", -1200], ["2026-12-05", "Kino", -1200]], { prefs: { seen: ["doppelt-1", "doppelt-2"] } });
    expect(ki.finds()).toEqual([]);
  });
  test("come without comparing all payments with each other, a hundred at once", async () => {
    await fill([...Array.from({ length: 300 }, (_, i): Line => ["2026-12-20", `Laden ${i}`, -5000]), ["2026-10-02", "Markt", -1000]]);
    const reads = readsOf(state.state.bookings);
    expect(ki.finds()).toHaveLength(100);
    expect(reads()).toBeLessThan(3000);
  });
});

test("the assistant only looks at accounts whose holder uses it too", async () => {
  const accounts = [{ id: "1", name: "Haushalt", withheld: true }, { id: "2", name: "Giro" }];
  const lines: Line[] = [["2026-12-05", "Kino", -1200]];
  const looks = () => ["1", "2", null].map((account) => confided({ account }));
  await fill(lines, { accounts, ki: { on: true } });
  expect(looks()).toEqual([false, true, true]);
  await fill(lines, { accounts, ki: { on: false } });
  expect(looks()).toEqual([false, false, false]);
});
