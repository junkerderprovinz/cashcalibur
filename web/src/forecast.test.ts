import { expect, test, vi } from "vitest";
import type { Account, Booking } from "./data.ts";
import { answer, booking } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { state, sync } = await import("./state.ts");
const { ahead, balanceToday, monthOn } = await import("./forecast.ts");

const contract = (name: string, account?: string, more = {}) => ({ id: name, name, amount: 16943, day: 1, next: "2027-01-01", account, category: null, from: "2026-01", notice: "", remind: false, ...more });
const account = (id: string, name: string) => ({ id, name, bank: null, balance: 100000, kind: "giro" });
const booked = (day: string, name: string, amount: number, more: Partial<Booking> = {}) => ({ ...booking(`${day} ${name}`, name), day, amount, ...more });
async function fill(more: Parameters<typeof answer>[0]) {
  vi.stubGlobal("fetch", async () => Response.json(answer({ accounts: [account("1", "Girokonto")], ...more })));
  await sync();
}

test("a contract leaves the account of its debits, or the main one while there are none", async () => {
  await fill({
    accounts: [account("1", "Girokonto"), account("2", "Gemeinschaftskonto")],
    contracts: [contract("Autokredit"), contract("Strom", "2")],
    bookings: [booking("7", "Stadtwerke")],
  });
  const taken = (a: Account) => new Set(ahead(a).flatMap((d) => d.list.map((e) => e.name)));
  expect(state.accounts.map(taken)).toEqual([new Set(["Autokredit"]), new Set(["Strom"])]);
});

test("a divided debit is expected once and is no daily spending", async () => {
  const rent = (day: string) => { const split = { id: day, sum: -100000 }; return [booked(day, "Lindenhof", -60000, { id: day, contract: "Lindenhof", split }), booked(day, "Lindenhof", -40000, { split })]; };
  await fill({ contracts: [contract("Lindenhof", "1", { amount: 100000, day: 3, next: "2027-01-03" })], bookings: [...rent("2026-12-03"), ...rent("2026-11-03")] });
  expect(ahead(state.accounts[0]).find((d) => d.day === "2027-01-03")!.v).toBeCloseTo(0, 5);
});

const expected = (day: string, name: string, amount: number, more = {}) => ({ id: name, day, due: day, name, amount, category: null, account: "1", ...more });
const on = (list: { day: string; v: number }[], ...days: string[]) => days.map((day) => Math.round(list.find((d) => d.day === `2026-12-${day}`)!.v * 100) / 100);

test("a booking dated ahead leaves the account on its day and only once", async () => {
  await fill({
    contracts: [contract("Abo", "1", { amount: 900, day: 27, next: "2026-12-27" })],
    upcoming: [expected("2026-12-27", "Abo", -900, { contract: "Abo" }), expected("2026-12-28", "Gehalt", 300000)],
    bookings: [booked("2027-01-02", "Hotel", -10000), booked("2026-12-28", "Werkstatt", -50000), booked("2026-12-20", "Markt", -1200)],
  });
  expect(balanceToday(state.accounts[0])).toBe(1600);
  expect(on(monthOn(state.accounts[0]), "19", "20", "24", "26", "27", "28", "31")).toEqual([1612, 1600, 1600, 1600, 1591, 4091, 4091]);
  expect(on(ahead(state.accounts[0]), "24", "27", "28")).toEqual([1600, 1591, 1091]);
  expect(ahead(state.accounts[0]).find((d) => d.day === "2027-01-02")!.v).toBeCloseTo(991, 5);
});

test("a transfer that is booked for this month already does not come again", async () => {
  const move = (day: string) => booked(day, "Tagesgeld", -10000, { route: ["1", null] });
  await fill({ bookings: [move("2026-12-28"), move("2026-11-28"), move("2026-10-28"), booked("2026-10-01", "Markt", 0)] });
  expect(ahead(state.accounts[0]).flatMap((d) => d.list.map((e) => [d.day, e.name])).slice(0, 2)).toEqual([["2026-12-28", "Tagesgeld"], ["2027-01-28", "Tagesgeld"]]);
});
