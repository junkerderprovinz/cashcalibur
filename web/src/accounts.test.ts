import { expect, test, vi } from "vitest";
import type { Account, Bank } from "./data.ts";
import { accountsAt, bankOf, effect, overdrawnKinds, shareable, synced, typeOf, worthByKind } from "./store.ts";

const account = (patch: Partial<Account>): Account => ({ id: "1", name: "Giro", bank: "Hafenbank", connected: true, balance: 0, ...patch });
const { shared } = vi.hoisted(() => ({ shared: { today: "2026-05-20", currency: "EUR", bookings: [], prefs: {}, banks: [] as Bank[], accounts: [] as Account[], positions: [] } }));
vi.mock("./state.ts", () => ({ state: shared }));

test("an account the bank no longer brings is kept by hand, although a bank of its name is here", () => {
  const old = account({ id: "2", name: "Altes Konto", connected: false });
  shared.accounts = [account({}), old];
  shared.banks = [{ name: "Hafenbank", via: "enable", until: null, synced: "2026-05-20T10:00:00Z", trouble: null }];
  expect([synced(old), bankOf(old), accountsAt("Hafenbank").map((a) => a.id)]).toEqual([false, undefined, ["1"]]);
  expect(bankOf(shared.accounts[0])).toBe(shared.banks[0]);
});
test("foreign money counts at the rate of the balance", () => {
  const dollars = account({ rates: { USD: 0.8 }, balance: 80_000 });
  const house = { amount: 90_909.09, raw: 100_000, currency: "USD" };
  expect(dollars.balance - effect(dollars, house)).toBe(0);
  expect(effect(dollars, { amount: -12.5 })).toBe(-12.5);
  expect(effect(account({}), house)).toBe(90_909.09);
});
test("an account of a bank stays a current account when the bank stops bringing it", () => {
  expect(typeOf(account({}))).toBe("giro");
  expect(typeOf(account({ connected: false }))).toBe("giro");
  expect(typeOf(account({ bank: null, connected: false }))).toBe("bar");
});
test("an archived account is offered for sharing only while somebody still sees it", () => {
  shared.accounts = [account({}), account({ id: "2", archived: true }), account({ id: "3", archived: true })];
  expect(shareable(["2"]).map((a) => a.id)).toEqual(["1", "2"]);
});
test("a kind in the minus stands apart from those that share the wealth", () => {
  shared.accounts = [account({ balance: 900 }), account({ id: "2", kind: "sparen", balance: 100.1 }), account({ id: "3", bank: null, connected: false, balance: -313 }), account({ id: "4", kind: "depot" })];
  expect(worthByKind().map((k) => [k.name, k.sum])).toEqual([["Girokonto", 900], ["Sparen", 100.1]]);
  expect(overdrawnKinds().map((k) => [k.name, k.sum])).toEqual([["Bargeld", -313]]);
});
test("cents that cancel out leave no kind behind", () => {
  shared.accounts = [account({ balance: 0.1 }), account({ id: "2", balance: 0.2 }), account({ id: "3", balance: -0.3 })];
  expect([worthByKind(), overdrawnKinds()]).toEqual([[], []]);
});
