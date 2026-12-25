import { expect, test, vi } from "vitest";
import type { Account, Bank } from "./data.ts";
import { accountsAt, bankOf, effect, overdrawnKinds, shareable, synced, worthByKind } from "./store.ts";

const account = (patch: Partial<Account>): Account => ({ id: "1", holder: "1", name: "Giro", bank: "Hafenbank", connected: true, balance: 0, kind: "giro", ...patch });
const { shared } = vi.hoisted(() => ({ shared: { person: { id: "1" }, today: "2026-05-20", currency: "EUR", bookings: [], prefs: {}, banks: [] as Bank[], accounts: [] as Account[], positions: [] } }));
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
test("I can share my own accounts, and archived ones only while somebody still sees them", () => {
  shared.accounts = [account({ shared: [] }), account({ id: "2", archived: true, shared: ["7"] }), account({ id: "3", archived: true, shared: ["8"] }), account({ id: "4", holder: "7" })];
  expect(shareable("7").map((a) => a.id)).toEqual(["1", "2"]);
});
test("a kind in the minus stands apart from those that share the wealth", () => {
  shared.accounts = [account({ balance: 900 }), account({ id: "2", kind: "sparen", balance: 100.1 }), account({ id: "3", bank: null, connected: false, balance: -313, kind: "bar" }), account({ id: "4", kind: "depot" })];
  expect(worthByKind().map((k) => [k.name, k.sum])).toEqual([["Girokonto", 900], ["Sparen", 100.1]]);
  expect(overdrawnKinds().map((k) => [k.name, k.sum])).toEqual([["Bargeld", -313]]);
});
test("the wealth is split so that a card, savings and a deposit are found under their own names", () => {
  const of = (sort: Account["sort"], kind: Account["kind"], balance: number) => account({ id: sort, sort, kind, balance });
  shared.accounts = [of("kreditkarte", "giro", -313), of("gemeinschaft", "giro", 100), of("online", "giro", 20), of("bargeld", "bar", 5), of("festgeld", "sparen", 1000), of("leben", "sparen", 400), of("depot", "depot", 70), of("kaution", "sparen", 900), account({ id: "0", kind: "krypto", balance: 1 })];
  expect(worthByKind().map((k) => [k.name, k.sum])).toEqual([["Girokonto", 100], ["Guthaben", 20], ["Bargeld", 5], ["Sparen", 1000], ["Vorsorge", 400], ["Depot", 70], ["Krypto", 1], ["Sonstiges", 900]]);
  expect(overdrawnKinds().map((k) => [k.name, k.sum])).toEqual([["Kreditkarte", -313]]);
});
test("cents that cancel out leave no kind behind", () => {
  shared.accounts = [account({ balance: 0.1 }), account({ id: "2", balance: 0.2 }), account({ id: "3", balance: -0.3 })];
  expect([worthByKind(), overdrawnKinds()]).toEqual([[], []]);
});
