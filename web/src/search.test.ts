import { expect, test, vi } from "vitest";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
const { state, sync } = await import("./state.ts");
const { found, settingsFor, withLatest } = await import("./search.ts");

const account = (id: string, name: string, more = {}) => ({ id, name, bank: null, balance: 0, kind: "giro", holder: "1", ...more });
const contract = (name: string, amount: number, more = {}) => ({ id: name, name, amount, day: 1, category: "Wohnen", from: "2026-01", every: 1, ...more });
const category = (name: string, ...subs: string[]) => ({ id: name, name, art: null, hue: 1, subs: subs.map((s) => ({ id: s, name: s, art: null })) });
async function fill(more: Parameters<typeof answer>[0]) {
  vi.stubGlobal("fetch", async () => Response.json(answer(more)));
  await sync();
}
const names = (list: { name: string }[]) => list.map((x) => x.name);

test("finds a word in every kind of thing", async () => {
  await fill({
    accounts: [account("1", "Autokonto")], contracts: [contract("Autoversicherung", 41260)], bookings: [booking("1", "Autohaus Berg")],
    goals: [{ id: "1", name: "Neues Auto", art: "auto", target: 1000, saved: 0, monthly: 0, account: "1" }], projects: [{ id: "1", name: "Autoreise", art: "auto", from: "2026-01-01", to: "2026-02-01", budget: null }],
    categories: [category("Mobilität", "Autoteile")],
  });
  const all = found(" AUTO ");
  expect([all.accounts, all.contracts, all.goals, all.projects, all.bookings].map(names)).toEqual([["Autokonto"], ["Autoversicherung"], ["Neues Auto"], ["Autoreise"], ["Autohaus Berg"]]);
  expect(all.categories.map(({ c, sub }) => [c.name, sub])).toEqual([["Mobilität", "Autoteile"]]);
});

test("finds nothing before a word is typed", async () => {
  await fill({ bookings: [booking("1", "Bäcker")] });
  expect(Object.values(found("  ")).flat()).toEqual([]);
});

test("finds amounts of bookings and contracts", async () => {
  await fill({ accounts: [account("1", "Giro")], contracts: [contract("Handy", 1499), contract("Miete", 89000)], bookings: [{ ...booking("1", "Bäcker"), amount: -1499 }, booking("2", "Kino")] });
  expect([names(found("14,99").contracts), names(found("14,99 €").bookings)]).toEqual([["Handy"], ["Bäcker"]]);
});

test("a loan stands for its contract", async () => {
  await fill({ contracts: [contract("Autokredit", 16943)], loans: [{ id: "1", name: "Autokredit", art: "auto", sum: 1000000, rate: 3, pay: 16943, from: "2026-01", extras: [] }] });
  expect([names(found("auto").contracts), names(found("auto").loans)]).toEqual([[], ["Autokredit"]]);
});

test("names that begin with the word come first", async () => {
  await fill({ contracts: [contract("Mein Strom", 100), contract("Handy", 100, { category: "Strom" }), contract("Stromwerk", 100)] });
  expect(names(found("strom").contracts)).toEqual(["Stromwerk", "Mein Strom", "Handy"]);
});

test("archived accounts come last", async () => {
  await fill({ accounts: [account("1", "Giro alt", { archived: true }), account("2", "Mein Giro")] });
  expect(names(found("giro").accounts)).toEqual(["Mein Giro", "Giro alt"]);
});

test("knows settings by other words and leaves out what somebody cannot use", async () => {
  await fill({ backups: {} });
  expect(names(settingsFor("kennwort"))).toContain("Passwort");
  expect(names(settingsFor("backup"))).toContain("Automatische Sicherung");
  await fill({ person: { id: "1", name: "Mara", owner: false } });
  expect(names(settingsFor("backup"))).not.toContain("Automatische Sicherung");
});

test("finds what is still under guarantee by that word", async () => {
  await fill({ bookings: [{ ...booking("1", "Waschmaschine"), receipt: true, guarantee: "2099-01-01" }, { ...booking("2", "Toaster"), receipt: true, guarantee: "2020-01-01" }, booking("3", "Kino")] });
  expect([found("garantie"), found("kino")].map((all) => names(all.receipts))).toEqual([["Waschmaschine"], []]);
});

test("everybody finds the papers for the tax return where they have them", async () => {
  await fill({ backups: {} });
  expect(settingsFor("finanzamt").map((s) => s.page)).toEqual(["allgemein"]);
  await fill({ person: { id: "1", name: "Mara", owner: false } });
  expect(settingsFor("finanzamt").map((s) => s.page)).toEqual(["daten"]);
});

test("keeps the last five words, the newest first and each only once", () => {
  expect(withLatest(["Strom", "Peru"], " strom ")).toEqual(["strom", "Peru"]);
  expect(withLatest(["a", "b", "c", "d", "e"], "f")).toEqual(["f", "a", "b", "c", "d"]);
  expect(withLatest(["a"], "  ")).toEqual(["a"]);
});

test("the last words are part of what a person arranged", async () => {
  await fill({ prefs: { searched: ["Peru"] } });
  expect(state.searched).toEqual(["Peru"]);
  await fill({});
  expect(state.searched).toEqual([]);
});
