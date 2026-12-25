import { expect, test, vi } from "vitest";
import type { Account } from "./data.ts";
import { arrived, hints, takers } from "./arrival.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[] } }));
vi.mock("./state.ts", () => ({ state: shared }));

const HERE = [{ id: "a", name: "Giro" }];

test("says where the bookings of a file without an account name go", () => {
  expect(hints({ accounts: [{ name: "", account: "a" }], undated: 0 }, HERE, true)).toBe("In der Datei steht kein Kontoname. Die Buchungen kommen zu „Giro“.");
  expect(hints({ accounts: [{ name: "", account: null }], undated: 0 }, HERE, true)).toBe("In der Datei steht kein Kontoname. Für die Buchungen entsteht ein neues Konto.");
  expect(hints({ accounts: [{ name: "", account: null }], undated: 0 }, HERE, false)).toBe("In der Datei steht kein Kontoname. Wähl bei „Konto“ aus, wohin die Buchungen sollen.");
  expect(hints({ accounts: [{ name: "Sparbuch", account: null }], undated: 0 }, HERE, true)).toBe("");
});

test("counts the lines without a day", () => {
  expect(hints({ accounts: [], undated: 1 }, HERE, true)).toBe("Eine Zeile bleibt weg, weil ich ihr Datum nicht lesen kann.");
  expect(hints({ accounts: [], undated: 3 }, HERE, true)).toBe("3 Zeilen bleiben weg, weil ich ihr Datum nicht lesen kann.");
});

test("names new accounts where no booking came with them", () => {
  const [here, fresh] = [{ name: "Giro", account: "a" }, { name: "Sparbuch", account: null }];
  expect(arrived(2, [here, fresh], "YNAB")).toBe("2 Buchungen aus YNAB sind jetzt hier.");
  expect(arrived(1, [here], "YNAB")).toBe("1 Buchung aus YNAB ist jetzt hier.");
  expect(arrived(0, [here, fresh], "YNAB")).toBe("1 Konto aus YNAB ist jetzt hier.");
  expect(arrived(0, [here], "YNAB")).toBe("Es war schon alles da.");
});

test("offers every account but coins and what is put away", () => {
  const account = (id: string, more: Partial<Account>): Account => ({ id, name: id, bank: null, connected: false, balance: 0, kind: "bar", ...more });
  shared.accounts = [account("1", { bank: "Hafenbank", connected: true }), account("2", {}), account("3", { kind: "krypto" }), account("4", { archived: true }), account("5", { kind: "depot" })];
  expect(takers().map((a) => a.id)).toEqual(["1", "2", "5"]);
});
