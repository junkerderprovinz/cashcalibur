import { afterEach, describe, expect, test, vi } from "vitest";
import type { Booking, Category } from "./data.ts";
import { readsOf } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.stubGlobal("window", globalThis);
const state = await import("./state.ts");
const store = await import("./store.ts");
afterEach(() => { state.set({ filter: {}, find: "", hide: false }); state.forget(); });

let rev = 0;
/** Fills the page the way the server does, in cents. */
async function fill(more: { categories?: Partial<Category>[]; bookings?: Partial<Booking>[] }) {
  const reply = {
    rev: ++rev, full: true, gone: [], today: "2026-12-24", currency: "EUR", person: { name: "", owner: true }, prefs: {}, ki: {}, accounts: [{ id: "1", name: "Girokonto", bank: null, balance: 0 }],
    banks: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], worth: [], people: [], locked: false, bookings: [], categories: [], ...more,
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

describe("money that a shop may have sent back", () => {
  const paid = (id: string, day: string, more: Partial<Booking> = {}) => ({ ...booking(-5000), id, day, category: "Boote", ...more });
  const came = (id: string, day: string, more: Partial<Booking> = {}) => ({ ...booking(2000), id, day, ...more });
  const ideas = () => store.refundIdeas().map(({ b, to }) => [b.id, to.id]);
  test("goes with the newest purchase there in the 60 days before", async () => {
    await fill({ categories: [boats], bookings: [paid("1", "2026-09-20"), paid("2", "2026-10-21"), paid("3", "2026-11-02"), came("4", "2026-12-20"), paid("5", "2026-12-21")] });
    expect(ideas()).toEqual([["4", "3"]]);
    await fill({ categories: [boats], bookings: [paid("1", "2026-10-20"), came("4", "2026-12-20")] });
    expect(ideas()).toEqual([]);
    await fill({ categories: [boats], bookings: [paid("1", "2026-10-21"), came("4", "2026-12-20")] });
    expect(ideas()).toEqual([["4", "1"]]);
  });
  test("is no more than was paid, from the last 60 days and from the same shop", async () => {
    await fill({ categories: [boats], bookings: [paid("1", "2026-12-01"), came("2", "2026-12-20", { amount: 5001 }), came("3", "2026-12-20", { name: "Hafen" }), came("4", "2026-12-20", { refundOf: "1", amount: 1000 }), paid("5", "2026-10-01"), came("6", "2026-10-24")] });
    expect(ideas()).toEqual([]);
  });
  test("is found without comparing every payment with every booking, for the newest hundred", async () => {
    const many = Array.from({ length: 300 }, (_, i) => came(String(i + 2), "2026-12-20", { amount: 1 }));
    await fill({ categories: [boats], bookings: [paid("1", "2026-12-01"), ...many] });
    const reads = readsOf(state.state.bookings);
    expect(state.state.bookings.filter(store.refundIdea)).toHaveLength(300);
    expect(reads()).toBeLessThan(1000);
    expect([ideas().length, ideas()[0]]).toEqual([100, ["301", "1"]]);
  });
});
