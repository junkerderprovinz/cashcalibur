import { afterEach, describe, expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const format = await import("./format.ts");
const state = await import("./state.ts");

describe("a typed amount", () => {
  const read = (list: [string, number][]) => expect(list.map(([text]) => [text, format.toNumber(text)])).toEqual(list);
  test("may have a comma or a dot before its cents", () => {
    read([["12,50", 12.5], ["12.50", 12.5], ["12.5", 12.5], ["12,5", 12.5], ["12,", 12], ["12.", 12], [",5", 0.5], ["1234.50", 1234.5], ["-12.50", -12.5]]);
  });
  test("may be grouped in threes", () => {
    read([["1.250", 1250], ["1.250,50", 1250.5], ["1.250.000", 1250000], ["1.234.567,89", 1234567.89], ["-1.250", -1250]]);
  });
  test("may be written the English way", () => {
    read([["1,250.50", 1250.5], ["1,234,567", 1234567], ["1,250", 1.25]]);
  });
  test("takes three digits after a dot for cents where they cannot be a group", () => {
    read([["0.500", 0.5], ["1234.500", 1234.5]]);
  });
  test("is none where the marks make no sense", () => {
    read([["12.5.0", NaN], ["1.25,50", NaN], ["1,2,3", NaN], [",", NaN], ["-", NaN]]);
  });
});

test("a dot in an interest rate is always the decimal mark", () => {
  expect(["3.5", "3,5", "3.125", "3,125", "4"].map(format.toRate)).toEqual([3.5, 3.5, 3.125, 3.125, 4]);
});

test("an amount goes back into its field as it was typed", () => {
  expect([1500, 1500.5, 0.05].map(format.asTyped)).toEqual(["1500", "1500,50", "0,05"]);
});

describe("an amount is found", () => {
  afterEach(() => state.set({ hide: false }));
  const found = (list: string[], amount: number) => list.filter((q) => !format.hasAmount(q, amount));
  test("however it is written", () => {
    expect(found(["1250", "1250,00", "1.250,00", "1.250", "1.250,00 €", "-1.250,00", "\u22121.250,00\u00a0€", "1250.00", "250,0"], -1250)).toEqual([]);
  });
  test("while the amounts are hidden, too", () => {
    state.set({ hide: true });
    expect(found(["1.250,00", "1250"], 1250)).toEqual([]);
  });
  test("by nothing but digits", () => {
    expect(["", "-", "€", "rewe", "1251", "e-bike"].filter((q) => format.hasAmount(q, 1250))).toEqual([]);
  });
});

test("the sign of an amount and its spoken name follow the main currency", async () => {
  expect([format.currencySign(), format.currencyName()]).toEqual(["€", "Euro"]);
  const none = { rev: 1, full: true, gone: [], today: "2026-12-24", person: { name: "", owner: true }, bookings: [], prefs: {}, ki: {}, accounts: [], banks: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], worth: [], people: [], locked: false, categories: [] };
  vi.stubGlobal("fetch", async () => Response.json({ ...none, currency: "USD" }));
  await state.sync();
  expect([format.currencySign(), format.currencyName()]).toEqual(["$", "US-Dollar"]);
});

test("a file never has a size of nothing and shows its megabytes with a comma", () => {
  expect([120, 90_112, 999_999, 1_000_000, 4_360_000, 312_000_000].map(format.fileSize)).toEqual(["1 KB", "91 KB", "1000 KB", "1 MB", "4,4 MB", "312 MB"]);
});

test("a day that no calendar has is unknown", () => {
  expect([format.farMonth("10000-05"), format.farMonth(""), format.farDay("2027-03-99"), format.monthName("bald")]).toEqual(Array(4).fill("unbekannt"));
});

describe("in English", () => {
  test("a typed amount has its dot before the cents", async () => {
    vi.resetModules();
    vi.stubGlobal("localStorage", { getItem: (key: string) => (key === "cashcalibur-language" ? "en" : null), setItem: () => {} });
    const english = await import("./format.ts");
    expect(["12.50", "1,250", "1,250.50", "1.250", "12,50"].map(english.toNumber)).toEqual([12.5, 1250, 1250.5, 1.25, 12.5]);
    expect(english.asTyped(1250)).toBe("1250");
    expect(english.asTyped(12.5)).toBe("12.50");
    expect(english.count(1)).toBe("1 transaction");
    expect(english.farDay("2026-12-30")).toBe("30 December 2026");
  });
});
