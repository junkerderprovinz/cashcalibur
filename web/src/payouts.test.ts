import { beforeEach, expect, test, vi } from "vitest";
import type { Account, Booking, Position } from "./data.ts";
import { bestDepot, nextPayout, paid } from "./payouts.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-12-05", currency: "EUR", bookings: [] as Partial<Booking>[], prefs: {}, accounts: [] as Partial<Account>[], positions: [] as Position[] } }));
vi.mock("./state.ts", () => ({ state: shared }));

const share = (id: string, account: string, months: number[], pieces = 100): Position => ({ id, account, name: id, isin: id, pieces, price: 10, paid: null, pays: { months, each: 0.5 } });
const payout = (position: string, day: string, amount: number) => ({ id: day, day, amount, position, name: "Broker" });
const depot = (id: string, archived = false): Partial<Account> => ({ id, name: `Depot ${id}`, kind: "depot", archived });

beforeEach(() => { Object.assign(shared, { today: "2026-12-05", bookings: [], accounts: [depot("1")], positions: [share("a", "1", [3, 6, 9, 12])] }); });

test("a payout of this month is announced until it is there", () => {
  expect(nextPayout()).toEqual({ month: "2026-12", sum: 50 });
  shared.bookings = [payout("a", "2026-12-20", 50)];
  expect(nextPayout()?.month).toBe("2027-03");
  shared.bookings.push(payout("a", "2026-12-21", -50));
  expect(nextPayout()?.month).toBe("2026-12");
});
test("a share that pays once a year is announced for the next one after that", () => {
  shared.positions = [share("a", "1", [12])];
  shared.bookings = [payout("a", "2026-12-04", 50)];
  expect(nextPayout()?.month).toBe("2027-12");
});
test("sold shares and archived depots announce no payout", () => {
  shared.accounts = [depot("1", true), depot("2")];
  shared.positions = [share("a", "1", [12]), share("b", "2", [1], 0), share("c", "2", [2])];
  expect(nextPayout()).toEqual({ month: "2027-02", sum: 50 });
  shared.accounts = [depot("1", true)];
  expect(nextPayout()).toBeNull();
});
test("a reversed payout is taken off the year", () => {
  shared.bookings = [payout("a", "2026-03-02", 5), payout("a", "2026-03-03", -5), payout("a", "2026-03-04", 4), payout("a", "2025-03-04", 7)];
  expect(paid()).toBe(4);
});
test("the card leads to the depot in use that paid the most", () => {
  shared.accounts = [depot("1", true), depot("2"), depot("3")];
  shared.positions = [share("a", "1", [3]), share("c", "3", [3])];
  shared.bookings = [payout("a", "2026-03-02", 500), payout("c", "2026-03-02", 120)];
  expect(bestDepot()?.id).toBe("3");
  shared.accounts = [depot("1", true)];
  expect(bestDepot()?.id).toBe("1");
});
