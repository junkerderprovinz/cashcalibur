import { beforeEach, expect, test, vi } from "vitest";
import type { Account, Booking, Pot } from "./data.ts";
import { arrived, byMonth, evenly, givenLine, giveLine, isEven, owes, shareOut, standingLine, withWhom } from "./pot.ts";

const { shared } = vi.hoisted(() => ({
  shared: { person: { id: "1" }, today: "2026-12-24", currency: "EUR", hide: false, bookings: [] as Booking[], accounts: [] as Partial<Account>[], people: [] as { id: string; name: string; joined: boolean }[], categories: [], pot: undefined as Pot | undefined },
}));
vi.mock("./state.ts", () => ({ state: shared }));

const pot = (more: Partial<Pot>): Pot => ({ expenses: [], transfers: [], settlements: [], ...more });
const plain = (text: string) => text.replace(/\u00a0/g, " ");
const came = (id: string, name: string, amount: number, day: string, more: Partial<Booking> = {}): Booking => ({ id, name, amount, day, category: null, account: "1", ...more });
beforeEach(() => {
  shared.people = [{ id: "1", name: "Alex", joined: true }, { id: "2", name: "Mara", joined: true }, { id: "3", name: "Kim", joined: true }, { id: "4", name: "Jo", joined: false }];
  shared.accounts = [{ id: "1", holder: "1" }, { id: "2", holder: "2" }];
  shared.bookings = [];
  shared.pot = pot({});
});

test("an even split adds up and gives the odd cents to the same people every time", () => {
  expect(evenly(60, 5, 7)).toEqual([12, 12, 12, 12, 12]);
  expect(evenly(10, 3, 0)).toEqual([3.34, 3.33, 3.33]);
  expect(evenly(10, 3, 1)).toEqual([3.33, 3.34, 3.33]);
  expect(evenly(0.05, 3, 2)).toEqual([0.02, 0.01, 0.02]);
  expect(evenly(0.02, 4, 3)).toEqual([0.01, 0, 0, 0.01]);
});
test("a cent more does not make a split uneven", () => {
  expect(isEven([3.34, 3.33, 3.33])).toBe(true);
  expect(isEven([12])).toBe(true);
  expect(isEven([3.35, 3.33])).toBe(false);
});

const WG = ["1", "2", "3"];
test("whoever has no amount of their own bears an even part of what is left", () => {
  expect(shareOut(90, WG, [], 0)).toEqual({ parts: { 1: 30, 2: 30, 3: 30 }, left: 0 });
  expect(shareOut(90, WG, [["1", 50]], 0)).toEqual({ parts: { 1: 50, 2: 20, 3: 20 }, left: 0 });
  expect(shareOut(10, WG, [["2", 0]], 0)).toEqual({ parts: { 1: 5, 2: 0, 3: 5 }, left: 0 });
});
test("once everybody has an amount, the one typed first makes up the rest", () => {
  expect(shareOut(100, ["1", "2"], [["1", 40], ["2", 70]], 0)).toEqual({ parts: { 1: 30, 2: 70 }, left: 0 });
  expect(shareOut(90, WG, [["3", 10], ["1", 50], ["2", 30]], 0)).toEqual({ parts: { 1: 50, 2: 30, 3: 10 }, left: 0 });
});
test("says how much of a split is too much or missing", () => {
  expect(shareOut(100, ["1", "2"], [["1", 120.5]], 0)).toEqual({ parts: { 1: 120.5, 2: 0 }, left: -20.5 });
  expect(shareOut(100, ["2"], [["2", 40]], 0)).toEqual({ parts: { 2: 40 }, left: 60 });
  expect(shareOut(100, [], [], 0)).toEqual({ parts: {}, left: 100 });
});
test("an amount of somebody who is left out does not count", () => {
  expect(shareOut(100, ["1", "2"], [["3", 40]], 0)).toEqual({ parts: { 1: 50, 2: 50 }, left: 0 });
});

test("says in one line how somebody stands", () => {
  expect(standingLine()).toBe("Alles ausgeglichen");
  shared.pot = pot({ transfers: [{ from: "2", to: "1", amount: 20 }, { from: "3", to: "1", amount: 16 }] });
  expect(plain(standingLine())).toBe("Du bekommst 36,00 €");
  expect(withWhom()).toBe("von Mara und Kim");
  shared.pot = pot({ transfers: [{ from: "1", to: "3", amount: 12 }] });
  expect(plain(standingLine())).toBe("Du schuldest 12,00 €");
  expect(withWhom()).toBe("an Kim");
});
test("what others owe each other leaves somebody even", () => {
  shared.pot = pot({ transfers: [{ from: "2", to: "3", amount: 5 }] });
  expect([owes(), standingLine()]).toEqual([0, "Alles ausgeglichen"]);
});
test("names who gives whom from the reader's side", () => {
  expect([["2", "1"], ["1", "2"], ["3", "2"]].map(([from, to]) => giveLine({ from, to, amount: 1 }))).toEqual(["Mara gibt dir", "Du gibst Mara", "Kim gibt Mara"]);
  expect([["2", "1"], ["1", "2"]].map(([from, to]) => givenLine({ from, to, amount: 1 }))).toEqual(["Mara hat dir gegeben", "Du hast Mara gegeben"]);
});

test("offers the money that fits by its amount or by its sender", () => {
  shared.bookings = [
    came("9", "Mara Lindner", 20, "2026-12-20"), came("8", "Lohnbüro", 36, "2026-12-19"), came("7", "Mara Lindner", 36, "2026-12-18"),
    came("6", "Lohnbüro", 12, "2026-12-17"), came("5", "Mara Lindner", 40, "2026-12-16"), came("4", "Mara Lindner", 36, "2026-09-01"), came("3", "Mara Lindner", -36, "2026-12-15"),
  ];
  expect(arrived({ from: "2", to: "1", amount: 36 }).map((b) => b.id)).toEqual(["7", "8", "9"]);
  expect(arrived({ from: "1", to: "2", amount: 36 })).toEqual([]);
});
test("does not offer money that has another meaning already", () => {
  shared.bookings = [
    came("1", "Mara", 36, "2026-12-20", { route: ["1", "2"] }), came("2", "Mara", 36, "2026-12-20", { refundOf: "9" }), came("3", "Mara", 36, "2026-12-20", { sub: "Gehalt" }),
    came("4", "Mara", 36, "2026-12-20", { account: "2" }), came("5", "Mara", 36, "2026-12-20", { fix: true }), came("6", "Mara", 36, "2026-12-20"), came("7", "Mara", 36, "2026-12-20", { aside: true }),
  ];
  shared.pot = pot({ settlements: [{ id: "1", from: "2", to: "1", amount: 36, day: "2026-12-20", booking: "6" }] });
  expect(arrived({ from: "2", to: "1", amount: 36 })).toEqual([]);
});

test("puts common expenses under their months with what they come to", () => {
  const paid = (id: string, day: string, amount: number) => ({ id, day, name: "Markt", amount, payer: "1", art: null, mine: 1 });
  shared.pot = pot({ expenses: [paid("3", "2026-12-20", 10.1), paid("2", "2026-12-02", 20.2), paid("1", "2026-11-30", 5)] });
  expect(byMonth().map((m) => [m.month, m.sum, m.list.map((e) => e.id)])).toEqual([["2026-12", 30.3, ["3", "2"]], ["2026-11", 5, ["1"]]]);
});
