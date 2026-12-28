import { expect, test, vi } from "vitest";
import type { Account, Person } from "./data.ts";
import { arrived, destination, goal, hints, takers } from "./arrival.ts";

const { shared } = vi.hoisted(() => ({ shared: { person: { id: "1" }, people: [] as Person[], today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[] } }));
vi.mock("./state.ts", () => ({ state: shared }));

const HERE = [{ id: "a", name: "Giro" }];

test("says where the bookings of a file without an account name go", () => {
  expect(hints({ accounts: [{ name: "", account: "a", count: 1 }], undated: 0, trades: 0 }, HERE)).toBe("In der Datei steht kein Kontoname. Die Buchungen kommen zu „Giro“.");
  expect(hints({ accounts: [{ name: "", account: null, count: 1 }], undated: 0, trades: 0 }, HERE)).toBe("In der Datei steht kein Kontoname. Für die Buchungen entsteht ein neues Konto.");
  expect(hints({ accounts: [{ name: "Sparbuch", account: null, count: 1 }], undated: 0, trades: 0 }, HERE)).toBe("");
});

test("counts the lines without a day", () => {
  expect(hints({ accounts: [], undated: 1, trades: 0 }, HERE)).toBe("Eine Zeile bleibt weg, weil ich ihr Datum nicht lesen kann.");
  expect(hints({ accounts: [], undated: 3, trades: 0 }, HERE)).toBe("3 Zeilen bleiben weg, weil ich ihr Datum nicht lesen kann.");
});

test("counts the trades that stay behind", () => {
  expect(hints({ accounts: [], undated: 0, trades: 1 }, HERE)).toBe("Eine Depotbuchung bleibt weg, weil ich nur Geldkonten übernehme.");
  expect(hints({ accounts: [], undated: 0, trades: 1200 }, HERE)).toBe("1.200 Depotbuchungen bleiben weg, weil ich nur Geldkonten übernehme.");
});

test("names new accounts where no booking came with them", () => {
  const [here, fresh] = [{ name: "Giro", account: "a", count: 1 }, { name: "Sparbuch", account: null, count: 1 }];
  expect(arrived(2, [here, fresh], "YNAB")).toBe("2 Buchungen aus YNAB sind jetzt hier.");
  expect(arrived(1, [here], "YNAB")).toBe("1 Buchung aus YNAB ist jetzt hier.");
  expect(arrived(0, [here, fresh], "YNAB")).toBe("1 Konto aus YNAB ist jetzt hier.");
  expect(arrived(0, [here], "YNAB")).toBe("Es war schon alles da.");
});

const account = (id: string, more: Partial<Account>): Account => ({ id, holder: "1", name: id, bank: null, connected: false, balance: 0, kind: "bar", ...more });

test("names the account every part of a file goes to", () => {
  shared.people = [{ id: "1", name: "Alex", owner: true, joined: true }, { id: "2", name: "Mara", owner: false, joined: true }];
  shared.accounts = [account("1", { name: "Giro" }), account("2", { name: "Haushalt", holder: "2" })];
  expect(["1", "2", null].map((id) => goal({ account: id }))).toEqual(["zu Giro", "zu Haushalt, von Mara", "neu"]);
});

test("offers every account but coins and what is put away", () => {
  shared.accounts = [account("1", { bank: "Hafenbank", connected: true }), account("2", {}), account("3", { kind: "krypto" }), account("4", { archived: true }), account("5", { kind: "depot" })];
  expect(takers().map((a) => a.id)).toEqual(["1", "2", "5"]);
});

test("offers what others share after my own accounts", () => {
  shared.accounts = [account("1", { holder: "2" }), account("2", {}), account("3", { holder: "2" }), account("4", {})];
  expect(takers().map((a) => a.id)).toEqual(["2", "4", "1", "3"]);
});

test("a statement only goes to an account of somebody else that was picked", () => {
  shared.accounts = [account("1", { name: "Giro" }), account("2", { name: "Haushalt", holder: "2" })];
  expect(destination("Giro")).toEqual({ account: "1" });
  expect(destination("Haushalt")).toEqual({ name: "Haushalt" });
  expect(destination("Haushalt", "2")).toEqual({ account: "2" });
});
