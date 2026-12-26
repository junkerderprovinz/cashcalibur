import { expect, test, vi } from "vitest";
import type { Account } from "./data.ts";
import { arrived, hints, takers } from "./arrival.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[] } }));
vi.mock("./state.ts", () => ({ state: shared }));

const HERE = [{ id: "a", name: "Giro" }];

test("says where the bookings of a file without an account name go", () => {
  expect(hints({ accounts: [{ name: "", account: "a" }], undated: 0, trades: 0 }, HERE)).toBe("In der Datei steht kein Kontoname. Die Buchungen kommen zu „Giro“.");
  expect(hints({ accounts: [{ name: "", account: null }], undated: 0, trades: 0 }, HERE)).toBe("In der Datei steht kein Kontoname. Für die Buchungen entsteht ein neues Konto.");
  expect(hints({ accounts: [{ name: "Sparbuch", account: null }], undated: 0, trades: 0 }, HERE)).toBe("");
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
  const [here, fresh] = [{ name: "Giro", account: "a" }, { name: "Sparbuch", account: null }];
  expect(arrived(2, [here, fresh], "YNAB")).toBe("2 Buchungen aus YNAB sind jetzt hier.");
  expect(arrived(1, [here], "YNAB")).toBe("1 Buchung aus YNAB ist jetzt hier.");
  expect(arrived(0, [here, fresh], "YNAB")).toBe("1 Konto aus YNAB ist jetzt hier.");
  expect(arrived(0, [here], "YNAB")).toBe("Es war schon alles da.");
});

test("offers every account but coins and what is put away", () => {
  const account = (id: string, more: Partial<Account>): Account => ({ id, holder: "1", name: id, bank: null, connected: false, balance: 0, kind: "bar", ...more });
  shared.accounts = [account("1", { bank: "Hafenbank", connected: true }), account("2", {}), account("3", { kind: "krypto" }), account("4", { archived: true }), account("5", { kind: "depot" })];
  expect(takers().map((a) => a.id)).toEqual(["1", "2", "5"]);
});
