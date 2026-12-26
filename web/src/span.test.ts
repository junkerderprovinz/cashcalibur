import { beforeEach, expect, test, vi } from "vitest";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
const { forget, set, state, sync } = await import("./state.ts");
const { listed, spanFilter, spanOf } = await import("./store.ts");
const { lastMonths, nameOf } = await import("./periods.ts");

const DAYS = ["2027-01-02", "2026-12-30", "2026-12-24", "2026-12-01", "2026-11-30", "2026-10-01", "2026-09-30", "2026-07-01", "2026-06-30", "2026-01-01", "2025-12-31", "2025-03-05"];
const shown = () => state.bookings.filter(listed).map((b) => b.day);
const choose = (span: Parameters<typeof spanFilter>[0]) => { set({ filter: { ...state.filter, ...spanFilter(span) } }); return shown(); };

beforeEach(async () => {
  forget();
  const bookings = DAYS.map((day, i) => ({ ...booking(String(i), "Markt"), day, category: i % 2 ? "Essen" : null }));
  vi.stubGlobal("fetch", async () => Response.json(answer({ bookings, categories: [{ id: "1", name: "Essen", subs: [] }] })));
  await sync();
  set({ filter: {} });
});

test("without a choice the list shows everything, planned bookings as well", () => {
  expect(spanOf(state.filter)).toBe("all");
  expect(shown()).toEqual(DAYS);
});

test("the last months count the running one, with what is planned in it", () => {
  expect(choose("month")).toEqual(DAYS.slice(1, 4));
  expect(choose("3")).toEqual(DAYS.slice(1, 6));
  expect(choose("6")).toEqual(DAYS.slice(1, 8));
  expect(choose("year")).toEqual(DAYS.slice(1, 10));
  expect(choose("all")).toEqual(DAYS);
});

test("one choice takes the place of the other and leaves the rest of the filter alone", () => {
  set({ filter: { category: "Essen" } });
  for (const span of ["month", "3", "6", "year", "own", "all"] as const) {
    choose(span);
    expect(spanOf(state.filter)).toBe(span);
    expect(state.filter.category).toBe("Essen");
  }
  expect(choose("3")).toEqual(["2026-12-30", "2026-12-01", "2026-10-01"]);
});

test("a stretch of your own starts with the days that are shown", () => {
  choose("3");
  choose("own");
  expect(state.filter.range).toEqual({ kind: "own", from: "2026-10-01", to: "2026-12-31" });
  set({ filter: { month: "2026-07" } });
  choose("own");
  expect(state.filter).toMatchObject({ month: undefined, range: { kind: "own", from: "2026-07-01", to: "2026-07-31" } });
  choose("all");
  choose("own");
  expect(state.filter.range).toEqual({ kind: "own", from: "2026-12-01", to: "2026-12-31" });
});

test("a single month keeps the one that is shown and starts with the running one", () => {
  expect(choose("one")).toEqual(DAYS.slice(1, 4));
  set({ filter: { month: "2026-07", category: "Essen" } });
  expect(spanOf(state.filter)).toBe("one");
  expect(choose("one")).toEqual(["2026-07-01"]);
  choose("year");
  choose("one");
  expect(state.filter).toMatchObject({ month: "2026-12", range: undefined, category: "Essen" });
});

test("what the evaluation sends along counts as a stretch of your own where the list has no name for it", () => {
  expect(spanOf({ range: lastMonths("6") })).toBe("6");
  expect(spanOf({ range: lastMonths("12") })).toBe("own");
});

test("the button that takes the filter away again names the time", () => {
  const name = (span: "3" | "6" | "year") => { choose(span); return nameOf(state.filter.range!); };
  expect([name("3"), name("6"), name("year")]).toEqual(["3 Monate", "6 Monate", "Dieses Jahr"]);
});
