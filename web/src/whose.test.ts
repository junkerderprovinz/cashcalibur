import { beforeEach, expect, test, vi } from "vitest";
import type { Account } from "./data.ts";
import { brought, byHand, candidates, left, newest } from "./whose.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[] } }));
vi.mock("./state.ts", () => ({ state: shared }));

const own = (id: string, name: string, more: Partial<Account> = {}): Account => ({ id, name, bank: null, connected: false, balance: 0, kind: "bar", ...more });
const ofBank = (id: string, name: string, more: Partial<Account> = {}): Account => ({ id, name, bank: "Hafenbank", connected: true, balance: 0, kind: "giro", ...more });
const names = (list: Account[]) => list.map((a) => a.name);
beforeEach(() => {
  shared.accounts = [own("1", "Haushalt"), own("2", "Tagesgeld", { kind: "sparen" }), own("3", "Bargeld"), own("4", "Altes Depot", { bank: "Nordbank", kind: "depot" }), own("5", "Früher", { archived: true }), ofBank("6", "Girokonto")];
});

test("a bank account can be what is kept by hand, but no cash and nothing archived", () => {
  expect(names(byHand())).toEqual(["Haushalt", "Tagesgeld", "Altes Depot"]);
  expect(names(candidates(ofBank("7", "Giro")))).toEqual(["Haushalt", "Tagesgeld"]);
});
test("a depot and coins are only offered what they could be", () => {
  expect(names(candidates(ofBank("7", "Depot", { kind: "depot" })))).toEqual(["Haushalt", "Altes Depot"]);
  expect(names(candidates(ofBank("7", "Wallet", { kind: "krypto" })))).toEqual(["Haushalt"]);
});
test("an account that was picked for one of the bank is not offered for a later one", () => {
  const asked = [ofBank("7", "Giro"), ofBank("8", "Zweites Giro"), ofBank("9", "Sparbuch")];
  const picks = { 7: undefined, 8: "1" };
  expect(asked.map((a) => names(left(a, asked, picks)))).toEqual([["Haushalt", "Tagesgeld"], ["Haushalt", "Tagesgeld"], ["Tagesgeld"]]);
});
test("asks only about what has just come", () => {
  const before = newest();
  expect(brought(before)).toEqual([]);
  shared.accounts = [...shared.accounts, ofBank("7", "Neu"), own("8", "Kasse")];
  expect(names(brought(before))).toEqual(["Neu"]);
});
test("has nothing to ask where no account is kept by hand", () => {
  shared.accounts = [own("1", "Bargeld"), ofBank("2", "Giro")];
  expect(brought(0)).toEqual([]);
});
