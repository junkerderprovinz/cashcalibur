import { beforeEach, expect, test, vi } from "vitest";
import type { Account } from "./data.ts";
import { brought, byHand, candidates, fresh, joining, left, named, newest } from "./whose.ts";

const { shared } = vi.hoisted(() => ({ shared: { person: { id: "1" }, today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[], widget: { shows: "free", small: true } } }));
vi.mock("./state.ts", () => ({ state: shared }));

const own = (id: string, name: string, more: Partial<Account> = {}): Account => ({ id, holder: "1", name, bank: null, connected: false, balance: 0, kind: "bar", ...more });
const ofBank = (id: string, name: string, more: Partial<Account> = {}): Account => ({ id, holder: "1", name, bank: "Hafenbank", connected: true, balance: 0, kind: "giro", ...more });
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
test("a credit card and a fixed term deposit kept by hand can be one of the bank, a depot only another depot", () => {
  shared.accounts = [own("1", "Gold", { kind: "giro", sort: "kreditkarte" }), own("2", "Zinsen", { kind: "sparen", sort: "festgeld" }), own("3", "Aktien", { kind: "depot", sort: "depot" })];
  expect(names(candidates(ofBank("7", "Visa")))).toEqual(["Gold", "Zinsen"]);
  expect(names(candidates(ofBank("7", "Depot", { kind: "depot" })))).toEqual(["Aktien"]);
});
test("the widget follows an account that goes on as another one", () => {
  const [giro, haushalt] = [shared.accounts[5], shared.accounts[0]];
  const join = { do: "joinAccount", id: "6", with: "1" };
  expect(joining(giro, haushalt)).toEqual([join]);
  shared.widget.shows = "6";
  expect(joining(giro, haushalt)).toEqual([join, { do: "prefs", patch: { widget: { shows: "1", small: true } } }]);
});
test("an account somebody shares with me is never one of my bank", () => {
  shared.accounts = [own("1", "Haushaltskonto", { holder: "2" }), own("2", "Sparbuch"), ofBank("3", "Giro"), ofBank("4", "Giro", { holder: "2" })];
  expect(names(candidates(shared.accounts[2]))).toEqual(["Sparbuch"]);
  expect(brought(2).map((a) => a.id)).toEqual(["3"]);
});
test("what has just come can be shared, whichever way it came", () => {
  const before = newest();
  shared.accounts = [...shared.accounts, ofBank("7", "Neu"), own("8", "Kasse"), ofBank("9", "Giro", { holder: "2" })];
  expect(names(fresh(before))).toEqual(["Neu", "Kasse"]);
});
test("a name means my own account, even where somebody shares one that is called the same", () => {
  shared.accounts = [own("1", "Girokonto", { holder: "2" }), own("2", "Girokonto"), own("3", "Haushalt", { holder: "2" })];
  expect(named("Girokonto")?.id).toBe("2");
  expect(named("Haushalt")).toBeUndefined();
});
