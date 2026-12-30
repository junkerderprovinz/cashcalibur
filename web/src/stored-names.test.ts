import { expect, test, vi } from "vitest";
import { answer, shelf } from "./fake-state.ts";

const kept = shelf();
kept.setItem("cashcalibur-language", "en");
vi.stubGlobal("localStorage", kept);
const { BASE, OPTIONAL, UNSPENT } = await import("./catalog.ts");
const { nth } = await import("./calendar.ts");
const { PICTURES } = await import("./data.ts");
const { named } = await import("./i18n.ts");
const { NAMES } = await import("./languages/names.ts");
const { PICTURES: ENGLISH } = await import("./languages/pictures.ts");
const { spell } = await import("./periods.ts");
const { RESERVE } = await import("./reserve-list.ts");
const { found } = await import("./search.ts");
const { SHARES, SORTS } = await import("./sorts.ts");
const { sync } = await import("./state.ts");
const names = await import("./stored-names.ts");

const CATALOGUE = [...BASE, ...OPTIONAL, ...UNSPENT];
const twice = (list: string[]) => list.filter((name, i) => list.indexOf(name) !== i);

test("every name in the catalogue has an English one", () => {
  expect(CATALOGUE.flatMap((c) => [c.name, ...c.subs.map(([name]) => name)]).filter((name) => !(name in NAMES))).toEqual([]);
});
test("no two names beside each other are the same in English", () => {
  expect(twice(CATALOGUE.map((c) => named(c.name)))).toEqual([]);
  expect(CATALOGUE.flatMap((c) => twice(c.subs.map(([name]) => named(name))))).toEqual([]);
});
test("every kind of account has an English name", () => {
  expect([...Object.values(SORTS).map((s) => s.name), ...Object.values(SHARES).map(([name]) => name)].filter((name) => !(name in NAMES))).toEqual([]);
});
test("every picture has an English name", () => {
  const all = [...PICTURES.map(([, name]) => name), ...RESERVE.flatMap(([group, list]) => [group, ...list.map(([, name]) => name)])];
  expect(all.filter((name) => !(name in ENGLISH || name in NAMES))).toEqual([]);
});

test("a category is found by the name on the screen and by the stored one", async () => {
  vi.stubGlobal("fetch", async () => Response.json(answer({ categories: [{ id: "1", name: "Lebensmittel", art: null, hue: 1, subs: [{ id: "2", name: "Getränke", art: null }] }] })));
  await sync();
  const hits = (word: string) => found(word).categories.map((c) => c.name);
  expect(["groceries", "lebensmittel", "drinks", "getränke"].map(hits)).toEqual([["Groceries"], ["Groceries"], ["Drinks"], ["Drinks"]]);
});
test("a typed name means a stored one in either language", () => {
  expect(["groceries", "Lebensmittel"].map((typed) => names.means(typed, "Lebensmittel"))).toEqual([true, true]);
  expect(names.means("Food", "Lebensmittel")).toBe(false);
});
test("a name nobody changed stays as it is stored", () => {
  expect(names.kept("Groceries", "Lebensmittel")).toBe("Lebensmittel");
  expect(names.kept("Food", "Lebensmittel")).toBe("Food");
  expect(names.kept("Groceries")).toBe("Groceries");
});

test("a day of the month has its ending", () => {
  expect([1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 31].map(nth)).toEqual(["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "31st"]);
});
test("a day of another year has its year behind a stroke", () => {
  expect(spell("2020-03-09", "2020-04-01")).toBe("9/3/20 to 1/4/20");
});
