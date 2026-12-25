import { afterEach, beforeAll, describe, expect, test, vi } from "vitest";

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

type Line = [day: string, name: string, cents: number, category?: string];
const booking = ([day, name, amount, category]: Line, i: number) => ({ id: String(i + 1), day, name, amount, category: category ?? null, account: "1" });
let rev = 0;
/** Fills the page the way the server does, in cents. */
async function fill(lines: Line[], { today = "2026-12-24", upcoming = [] as Line[] } = {}) {
  const category = (name: string, kind?: string) => ({ name, kind, art: null, hue: 1, limit: null, subs: [] });
  const reply = {
    rev: ++rev, full: true, gone: [], today, currency: "EUR", person: { id: "1", name: "", owner: true }, bookings: lines.map(booking), prefs: {}, ki: {},
    accounts: [{ id: "1", name: "Girokonto", bank: null, balance: 100000 }], banks: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: upcoming.map(booking), worth: [], partner: null, locked: false,
    categories: [category("Lebensmittel"), category("Geschenke"), category("Einkommen", "in"), category("Rücklage", "save"), category("Umbuchung", "move")],
  };
  vi.stubGlobal("fetch", async () => Response.json(reply));
  await state.sync();
}
const text = (s: string) => s.replaceAll("\u00a0", " ");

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
    await fill([["2026-11-07", "Sparplan", -10000, "Rücklage"], ["2026-12-10", "Tagesgeld", -20000, "Umbuchung"], ["2026-12-10", "Girokonto", 20000, "Umbuchung"]], { upcoming: [["2026-12-28", "Sparplan", -10000, "Rücklage"]] });
    expect(saved()).toBe("300 €");
  });
  test("has the first savings of a new year in January", async () => {
    await fill([["2026-12-10", "Sparplan", -10000, "Rücklage"], ["2027-01-05", "Sparplan", -15000, "Rücklage"]], { today: "2027-01-12" });
    expect(saved()).toBe("150 €");
  });
});
