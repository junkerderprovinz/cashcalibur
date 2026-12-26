import { beforeEach, expect, test, vi } from "vitest";
import type { Booking } from "./data.ts";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
const { forget, set, state, sync } = await import("./state.ts");
const { guaranteeSaid, lastChances, usualEnd } = await import("./guarantee.ts");
const { listed } = await import("./store.ts");

const until = (id: string, guarantee?: string) => ({ ...booking(id, id), receipt: true, guarantee });
async function has(bookings: Partial<Booking>[]) {
  vi.stubGlobal("fetch", async () => Response.json(answer({ today: "2026-12-22", bookings })));
  forget();
  await sync();
}
beforeEach(() => set({ filter: {} }));

test("two years after a purchase is the same day, or the last one of a shorter month", () => {
  expect([usualEnd("2026-12-20"), usualEnd("2028-02-29")]).toEqual(["2028-12-20", "2030-02-28"]);
});

test("a guarantee speaks up from a month before its end until its last day, the first to end first", async () => {
  await has([until("Kaffeemaschine", "2027-01-22"), until("Föhn", "2027-01-23"), until("Toaster", "2026-12-22"), until("Mixer", "2026-12-21"), until("Buch")]);
  expect(lastChances().map((b) => b.id)).toEqual(["Toaster", "Kaffeemaschine"]);
});

test("the filter leaves what is still under guarantee", async () => {
  await has([until("Kaffeemaschine", "2028-12-20"), until("Toaster", "2026-12-22"), until("Mixer", "2026-12-21"), until("Buch")]);
  set({ filter: { guarantee: true } });
  expect(state.bookings.filter(listed).map((b) => b.id)).toEqual(["Kaffeemaschine", "Toaster"]);
});

test("a guarantee names its year and whether it is over", async () => {
  await has([]);
  expect([guaranteeSaid("2028-12-20"), guaranteeSaid("2026-12-21")]).toEqual(["Garantie bis 20. Dezember 2028", "Garantie war bis 21. Dezember 2026"]);
});
