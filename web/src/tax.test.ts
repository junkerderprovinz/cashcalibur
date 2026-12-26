import { beforeEach, expect, test, vi } from "vitest";
import type { Booking } from "./data.ts";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
const { forget, set, state, sync } = await import("./state.ts");
const { countsForTax, gathered, usualYear } = await import("./tax.ts");
const { listed } = await import("./store.ts");

const CATEGORIES = [{ name: "Spenden", tax: true, subs: [{ name: "Verein" }] }, { name: "Wohnen", subs: [{ name: "Handwerker", tax: true }, { name: "Miete" }] }, { name: "Freizeit", subs: [] }];
async function has(bookings: Partial<Booking>[], today = "2026-12-24") {
  vi.stubGlobal("fetch", async () => Response.json(answer({ today, bookings, categories: CATEGORIES })));
  forget();
  await sync();
}
const bought = (id: string, category: string | null, more: object = {}) => ({ ...booking(id, id), category, ...more });
const names = () => state.bookings.filter(countsForTax).map((b) => b.id);
beforeEach(() => set({ filter: {} }));

test("a booking goes by its category or subcategory until it says otherwise itself", async () => {
  await has([
    bought("1", "Spenden", { sub: "Verein" }), bought("2", "Spenden", { tax: false }), bought("3", "Spenden", { aside: true }),
    bought("4", "Wohnen", { sub: "Handwerker" }), bought("5", "Wohnen", { sub: "Miete" }), bought("6", "Wohnen"),
    bought("7", "Freizeit", { tax: true }), bought("8", null), bought("9", null, { tax: true }),
  ]);
  expect(names()).toEqual(["9", "7", "4", "1"]);
  set({ filter: { tax: true } });
  expect(state.bookings.filter(listed).map((b) => b.id)).toEqual(["9", "7", "4", "1"]);
});

test("money back lowers the sum of its purchase, and what others bear is left out", async () => {
  await has([
    bought("1", "Freizeit", { tax: true, amount: -24900, receipt: true }), bought("2", "Freizeit", { amount: 4900, refundOf: "1" }), bought("3", "Freizeit", { amount: -100 }),
    bought("4", "Spenden", { amount: -10000, others: 4000 }), bought("5", "Spenden", { amount: -500, day: "2025-12-31" }),
  ]);
  expect(gathered("2026")).toEqual([
    { category: "Spenden", sum: -60, count: 1, receipts: 0 },
    { category: "Freizeit", sum: -200, count: 2, receipts: 1 },
  ]);
  expect(gathered("2025")).toEqual([{ category: "Spenden", sum: -5, count: 1, receipts: 0 }]);
});

test("the year on offer is the last one until the summer, where there is anything of it", async () => {
  const old = [bought("1", null, { day: "2025-05-01" })];
  await has(old, "2026-12-24");
  expect(usualYear()).toBe("2026");
  await has(old, "2026-04-01");
  expect(usualYear()).toBe("2025");
  await has([bought("1", null, { day: "2026-02-01" })], "2026-04-01");
  expect(usualYear()).toBe("2026");
});
