import { afterEach, beforeAll, describe, expect, test, vi } from "vitest";
import * as data from "./data.ts";
import type { Booking, Contract } from "./data.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.stubGlobal("window", globalThis);
vi.stubGlobal("document", { addEventListener() {} });
const go = vi.hoisted(() => vi.fn());
vi.mock("./ui.tsx", () => ({ go }));
vi.mock("./glyph.tsx", () => ({}));
vi.mock("./monthline.tsx", () => ({}));
vi.mock("./projects.tsx", () => ({}));
vi.mock("@glimstone/solid", () => ({}));
let state: typeof import("./state.ts");
let store: typeof import("./store.ts");
let flows: typeof import("./flows.ts");
let charts: typeof import("./charts.tsx");
let review: typeof import("./review.tsx");
let periods: typeof import("./periods.ts");
beforeAll(async () => {
  [state, store, flows, charts, review, periods] = await Promise.all([import("./state.ts"), import("./store.ts"), import("./flows.ts"), import("./charts.tsx"), import("./review.tsx"), import("./periods.ts")]);
});
afterEach(() => { state.set({ range: null, focus: null }); state.forget(); });

type Line = [day: string, name: string, cents: number, category?: string, more?: Partial<Pick<Booking, "account" | "route" | "sub" | "contract" | "split" | "others">>];
const booking = ([day, name, amount, category, more]: Line, i: number) => ({ id: String(i + 1), day, name, amount, category: category ?? null, account: "1", ...more });
let rev = 0;
/** Fills the page the way the server does, in cents. */
async function fill(lines: Line[], { today = "2026-12-24", upcoming = [] as Line[], contracts = [] as Partial<Contract>[] } = {}) {
  const category = (name: string, kind?: string) => ({ name, kind, art: null, hue: 1, limit: null, subs: [] });
  const reply = {
    rev: ++rev, full: true, gone: [], today, currency: "EUR", person: { id: "1", name: "", owner: true }, bookings: lines.map(booking), prefs: {}, ki: {},
    accounts: [["1", "Girokonto", "giro"], ["2", "Tagesgeld", "sparen"], ["3", "Haushalt", "giro"], ["4", "Depot", "depot"]].map(([id, name, kind]) => ({ id, name, kind, bank: null, balance: 100000 })), banks: [], contracts, candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: upcoming.map(booking), worth: [], people: [], locked: false,
    categories: [category("Lebensmittel"), category("Geschenke"), category("Einkommen", "in"), category("Rücklage", "save"), category("Umbuchung", "move")],
  };
  vi.stubGlobal("fetch", async () => Response.json(reply));
  await state.sync();
}
const text = (s: string) => s.replaceAll("\u00a0", " ");

test("the categories with money back and those with spending add up to the whole", async () => {
  await fill([["2026-10-20", "Markt", -20010, "Lebensmittel"], ["2026-11-05", "Markt", -50000, "Lebensmittel"], ["2026-11-06", "Laden", 27315, "Geschenke"], ["2026-11-07", "Kiosk", -480]]);
  const sums = (r: import("./periods.ts").Range) => [...store.spentParts(r), ...store.backParts(r)].map((p) => [p.name, p.sum]);
  const november = periods.monthRange("2026-11");
  expect(sums(november)).toEqual([["Lebensmittel", 500], [null, 4.8], ["Geschenke", -273.15]]);
  for (const r of [november, { kind: "own" as const, from: "2026-10-01", to: "2026-11-30" }, { kind: "own" as const, from: "2026-11-06", to: "2026-11-06" }])
    expect(sums(r).reduce((s, [, sum]) => s + Number(sum), 0)).toBeCloseTo(flows.spentAll(r), 2);
});

describe("where the money of a month went", () => {
  const november = () => periods.monthRange("2026-11");
  /** What came in has to fill the bands it is drawn into. */
  const balanced = () => {
    const { income, back, own, spent, saved, left } = flows.flowOf(november());
    expect(income + back + own).toBeCloseTo(spent.reduce((s, p) => s + p.sum, 0) + Math.max(0, saved) + Math.max(0, left), 2);
  };
  test("counts money back in a category without spending", async () => {
    await fill([["2026-11-02", "Gehalt", 200000, "Einkommen"], ["2026-11-05", "Markt", -50000, "Lebensmittel"], ["2026-11-06", "Laden", 30000, "Geschenke"], ["2026-11-07", "Sparplan", -10000, "Rücklage"]]);
    expect(flows.flowOf(november())).toMatchObject({ back: 300, out: 200, saved: 100, left: 1700, own: 0 });
    expect(flows.flowOf(november()).out).toBe(flows.spentAll(november()));
    balanced();
  });
  test("adds up when more came back than was spent", async () => {
    await fill([["2026-11-05", "Markt", -5000, "Lebensmittel"], ["2026-11-06", "Laden", 30000, "Geschenke"]]);
    expect(flows.flowOf(november())).toMatchObject({ out: -250, fixed: 0, left: 250 });
    balanced();
  });
  test("leaves out a category that came back to the cent", async () => {
    await fill([["2026-11-02", "Gehalt", 10000, "Einkommen"], ["2026-11-05", "Laden", -10, "Geschenke"], ["2026-11-06", "Laden", -20, "Geschenke"], ["2026-11-07", "Laden", 30, "Geschenke"]]);
    expect(flows.flowOf(november())).toMatchObject({ spent: [], back: 0, left: 100 });
  });
  test("adds up when savings had to help out", async () => {
    await fill([["2026-11-02", "Gehalt", 10000, "Einkommen"], ["2026-11-05", "Markt", -50000, "Lebensmittel"], ["2026-11-06", "Tagesgeld", 20000, "Rücklage"]]);
    expect(flows.flowOf(november())).toMatchObject({ left: -200, own: 400 });
    balanced();
  });
});

describe("what is still to come", () => {
  const december = () => periods.monthRange("2026-12");
  test("counts the salary as income although the employer paid something else since", async () => {
    await fill([["2026-12-10", "Muster GmbH", 24000, "Geschenke"], ["2026-11-28", "Muster GmbH", 300000, "Einkommen"]], { upcoming: [["2026-12-28", "Muster GmbH", 300000, "Einkommen"]] });
    expect(flows.flowOf(december())).toMatchObject({ income: 3000, back: 240, left: 3240 });
  });
  test("goes where the contract was debited last, whatever else has its name", async () => {
    const abo = { contract: "Abo" };
    await fill([["2026-12-20", "Abo", -6500, "Lebensmittel"], ["2026-11-27", "Abo", -900, "Geschenke", abo]], { upcoming: [["2026-12-27", "Abo", -900, "Lebensmittel", abo]], contracts: [{ name: "Abo" }] });
    expect(flows.flowOf(december()).spent).toEqual([{ name: "Lebensmittel", sum: 65 }, { name: "Geschenke", sum: 9 }]);
  });
  test("stays a move where the contract is paid by transfers", async () => {
    const plan = { contract: "Sparplan" };
    await fill([["2026-11-27", "Sparplan", -10000, "Umbuchung", plan]], { upcoming: [["2026-12-27", "Sparplan", -10000, "Geschenke", plan]], contracts: [{ name: "Sparplan" }] });
    expect(flows.flowOf(december())).toMatchObject({ spent: [], saved: 100 });
  });
  test("follows the name only while it has no category", async () => {
    await fill([["2026-12-20", "Bäcker", -500, "Lebensmittel"]]);
    expect(store.placeOf({ name: "Bäcker", category: null }).category).toBe("Lebensmittel");
    expect(store.placeOf({ name: "Bäcker", category: "Geschenke" }).category).toBe("Geschenke");
  });
});

describe("a divided debit", () => {
  const rent = (month: string, id: number): Line[] => [[`${month}-03`, "Lindenhof", -60000, "Geschenke", { contract: "Lindenhof", split: { id: String(id), sum: -100000 } }], [`${month}-03`, "Lindenhof", -40000, "Lebensmittel", { split: { id: String(id), sum: -100000 } }]];
  test("belongs to its contract with every part", async () => {
    await fill([...rent("2026-12", 1), ["2026-12-04", "Markt", -2400, "Lebensmittel"], ...rent("2026-11", 4)], { contracts: [{ name: "Lindenhof" }] });
    expect(flows.flowOf(periods.monthRange("2026-11"))).toMatchObject({ out: 1000, fixed: 1000 });
    expect(flows.byDay(periods.monthRange("2026-12")).filter((d) => d.sum).map((d) => [d.day, d.sum])).toEqual([["2026-12-04", 24]]);
    const { left, atPayday, days } = store.free();
    expect(left - atPayday).toBeCloseTo(days, 5);
  });
  test("makes nobody a regular", async () => {
    await fill([...rent("2026-12", 1), ...rent("2026-11", 3)], { contracts: [{ name: "Lindenhof" }] });
    expect(review.slides("2026").some((s) => s.id === "laden")).toBe(false);
  });
});

describe("a booking dated ahead", () => {
  test("is not spent before its day", async () => {
    await fill([["2026-12-28", "Werkstatt", -50000, "Geschenke"], ["2026-12-10", "Laden", -2400, "Geschenke"]]);
    const december = periods.monthRange("2026-12");
    expect(flows.spentAll(december)).toBe(flows.course(december).at(-1));
    expect([flows.spentAll(december), store.spentIn("Geschenke", december), store.spentOn("Geschenke", "2026-12")]).toEqual([24, 24, 24]);
    expect(store.spentParts(december)).toEqual([{ name: "Geschenke", sum: 24 }]);
    expect(Math.max(...flows.byDay(december).map((d) => d.sum))).toBe(24);
    const { left, atPayday, days } = store.free();
    expect(left - atPayday).toBeCloseTo(days, 5);
  });
  test("is part of what the whole month comes to", async () => {
    await fill([["2026-12-28", "Werkstatt", -50000, "Geschenke"]]);
    expect(flows.flowOf(periods.monthRange("2026-12")).out).toBe(500);
  });
});

describe("what was put aside", () => {
  const saved = async (...lines: [name: string, cents: number, category: string, more?: Line[4]][]) => {
    await fill(lines.map(([name, cents, category, more]) => ["2026-11-10", name, cents, category, more]));
    return flows.savedIn(state.state.bookings);
  };
  test("is a transfer to savings, less what came back", async () => {
    const way = (from: string, to: string) => ({ route: [from, to] }) as Line[4];
    expect(await saved(["Rücklage", -30000, "Umbuchung", way("1", "2")], ["Rücklage", 30000, "Umbuchung", { ...way("1", "2"), account: "2" }], ["Auto", 10000, "Umbuchung", way("2", "1")])).toBe(200);
  });
  test("is neither cash nor money for another everyday account", async () => {
    expect(await saved(["Automat", -10000, "Umbuchung", { sub: "Bargeldabhebung" }], ["Haushaltsgeld", -20000, "Umbuchung", { route: ["1", "3"] }])).toBeCloseTo(0);
    expect(await saved(["Haushaltsgeld", -20000, "Umbuchung"], ["Haushaltsgeld", 20000, "Umbuchung", { account: "3" }])).toBeCloseTo(0);
  });
  test("counts once when a depot buys with the money it got", async () => {
    const way: Line[4] = { route: ["1", "4"] };
    const paid: Parameters<typeof saved> = [["Broker", -10000, "Umbuchung", way], ["Broker", 10000, "Umbuchung", { ...way, account: "4" }]];
    expect(await saved(...paid)).toBe(100);
    expect(await saved(...paid, ["Weltfonds", -10000, "Rücklage", { account: "4" }])).toBe(100);
  });
});

describe("the way to a category", () => {
  test("shows the days it was tapped for", async () => {
    await fill([["2026-11-05", "Markt", -5000, "Lebensmittel"], ["2026-12-05", "Markt", -7000, "Lebensmittel"]]);
    store.setMonth("2026-11");
    charts.toCategory("Lebensmittel", periods.monthRange("2026-12"));
    expect(store.shownRange()).toEqual(periods.monthRange("2026-12"));
    expect(go).toHaveBeenLastCalledWith("auswertung/Lebensmittel");
  });
  test("keeps a month picked in a longer time", async () => {
    await fill([["2026-07-05", "Markt", -5000, "Lebensmittel"], ["2026-12-05", "Markt", -7000, "Lebensmittel"]]);
    store.setRange(periods.lastMonths("6"));
    store.setFocus("2026-11");
    charts.toCategory("Lebensmittel", store.shownRange());
    expect([state.state.range?.kind, state.state.focus]).toEqual(["6", "2026-11"]);
  });
});

describe("the review of the year", () => {
  const saved = () => text(review.slides(state.state.today.slice(0, 4)).find((s) => s.id === "sparen")!.big);
  test("counts what was put aside in the running month, but nothing that is only expected", async () => {
    await fill([["2026-11-07", "Sparplan", -10000, "Rücklage"], ["2026-12-10", "Tagesgeld", -20000, "Umbuchung"], ["2026-12-10", "Girokonto", 20000, "Umbuchung", { account: "2" }]], { upcoming: [["2026-12-28", "Sparplan", -10000, "Rücklage"]] });
    expect(saved()).toBe("300 €");
  });
  test("has the first savings of a new year in January", async () => {
    await fill([["2026-12-10", "Sparplan", -10000, "Rücklage"], ["2027-01-05", "Sparplan", -15000, "Rücklage"]], { today: "2027-01-12" });
    expect(saved()).toBe("150 €");
  });
});

test("only the own share of a common expense was spent, though all of it left the account", async () => {
  await fill([["2026-12-20", "Markthalle Süd", -6000, "Lebensmittel", { others: 4800 }], ["2026-12-19", "Bio-Eck", -1000, "Lebensmittel"]]);
  const month = periods.monthRange("2026-12");
  expect([flows.spentAll(month), store.spentIn("Lebensmittel", month)]).toEqual([22, 22]);
  expect([data.total(state.state.bookings), data.moved(state.state.bookings)]).toEqual([-22, -70]);
});
