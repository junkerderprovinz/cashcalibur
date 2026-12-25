import { afterEach, beforeAll, describe, expect, test, vi } from "vitest";
import type { Booking, Category } from "./data.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.stubGlobal("window", globalThis);
let state: typeof import("./state.ts");
let store: typeof import("./store.ts");
beforeAll(async () => { [state, store] = await Promise.all([import("./state.ts"), import("./store.ts")]); });
afterEach(() => { state.set({ filter: {}, find: "", hide: false }); state.forget(); });

let rev = 0;
/** Fills the page the way the server does, in cents. */
async function fill(more: { categories?: Partial<Category>[]; bookings?: Partial<Booking>[] }) {
  const reply = {
    rev: ++rev, full: true, gone: [], today: "2026-12-24", currency: "EUR", person: { name: "", owner: true }, prefs: {}, ki: {}, accounts: [{ id: "1", name: "Girokonto", bank: null, balance: 0 }],
    banks: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], worth: [], partner: null, locked: false, bookings: [], categories: [], ...more,
  };
  vi.stubGlobal("fetch", async () => Response.json(reply));
  await state.sync();
}
const boats = { id: "7", name: "Boote", subs: [{ name: "Segel", art: null }] };
const booking = (amount: number) => ({ id: "1", day: "2026-12-20", name: "Werft", amount, category: null, account: "1" });

describe("the filter of the bookings", () => {
  const after = async (filter: object, categories: Partial<Category>[]) => {
    await fill({ categories: [boats] });
    state.set({ filter });
    await fill({ categories });
    return JSON.parse(JSON.stringify(state.state.filter));
  };
  test("follows a category that another device renames", async () => {
    expect(await after({ category: "Boote", sub: "Segel", month: "2026-12" }, [{ ...boats, name: "Schiffe" }])).toEqual({ category: "Schiffe", sub: "Segel", month: "2026-12" });
  });
  test("falls away with a category that another device deletes", async () => {
    expect(await after({ category: "Boote", sub: "Segel", month: "2026-12" }, [])).toEqual({ month: "2026-12" });
  });
  test("keeps to the category when only its subcategory is gone", async () => {
    expect(await after({ category: "Boote", sub: "Segel" }, [{ ...boats, subs: [] }])).toEqual({ category: "Boote" });
    expect(await after({ category: "Boote", sub: "Ohne Unterkategorie" }, [{ ...boats, subs: [] }])).toEqual({ category: "Boote", sub: "Ohne Unterkategorie" });
  });
  test("stays when it means bookings without a category", async () => {
    expect(await after({ category: "Ohne Kategorie" }, [])).toEqual({ category: "Ohne Kategorie" });
    expect(await after({ category: "Korrektur" }, [])).toEqual({ category: "Korrektur" });
  });
});

test("the list finds an amount the way the page shows it", async () => {
  await fill({ bookings: [booking(-125000)] });
  const found = (find: string) => { state.set({ find }); return state.state.bookings.filter(store.listed).length; };
  expect(["1.250,00", "1250,00", "-1.250,00 €", "werft", "1.251"].map(found)).toEqual([1, 1, 1, 1, 0]);
});

test("a window keeps to its thing under a new name and lets go of a deleted one", async () => {
  await fill({ categories: [boats] });
  const category = store.held(() => state.state.categories, "Boote");
  await fill({ categories: [{ ...boats, name: "Schiffe" }] });
  expect(category()?.name).toBe("Schiffe");
  await fill({ categories: [{ ...boats, id: "8" }] });
  expect(category()).toBeUndefined();
  expect(store.held(() => state.state.categories, undefined)()).toBeUndefined();
});
