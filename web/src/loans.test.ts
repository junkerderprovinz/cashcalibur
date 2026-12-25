import { beforeAll, expect, test, vi } from "vitest";
import type { Loan } from "./data.ts";
import { answer } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
let loans: typeof import("./loans.ts");
let state: typeof import("./state.ts");
beforeAll(async () => {
  vi.setSystemTime("2026-12-22T12:00");
  [loans, state] = await Promise.all([import("./loans.ts"), import("./state.ts")]);
});

const car = (more: Partial<Loan> = {}): Loan => ({ id: "1", name: "Auto", art: "auto", sum: 1200, rate: 0, pay: 100, from: "2026-07", extras: [], ...more });

test("a loan ends with its last payment", () => {
  expect(loans.loanNow(car())).toMatchObject({ left: 600, end: "2027-06", months: 6, next: "2027-01" });
});

test("an extra payment ends the loan sooner or lowers the rate", () => {
  const extra = { day: "2026-12-10", amount: 300 };
  expect(loans.loanNow(loans.withExtra(car(), { ...extra, mode: "sooner" }))).toMatchObject({ left: 300, end: "2027-03", pay: 100 });
  expect(loans.loanNow(loans.withExtra(car(), { ...extra, mode: "less" }))).toMatchObject({ left: 300, end: "2027-06", pay: 50 });
});

test("a loan that is paid off has nothing ahead", () => {
  expect(loans.loanNow(car({ from: "2025-01" }))).toMatchObject({ left: 0, end: "2025-12", months: 0, next: "" });
});

const FUTURE = { sum: 6000, pay: 200, from: "2027-06" };

test("an extra payment before the first rate lowers the loan", () => {
  const extra = { day: "2026-12-10", amount: 1000 };
  expect(loans.loanNow(car(FUTURE))).toMatchObject({ left: 6000, end: "2029-11", pay: 200 });
  expect(loans.loanNow(loans.withExtra(car(FUTURE), { ...extra, mode: "less" }))).toMatchObject({ left: 5000, end: "2029-11", pay: 166.67 });
  expect(loans.loanNow(loans.withExtra(car(FUTURE), { ...extra, mode: "sooner" }))).toMatchObject({ left: 5000, end: "2029-06", pay: 200 });
});

test("an extra payment of everything before the first rate pays the loan off", () => {
  expect(loans.loanNow(loans.withExtra(car(FUTURE), { day: "2026-12-10", amount: 6000, mode: "less" }))).toMatchObject({ left: 0, end: "", next: "", months: 0, share: 1 });
});

test("a loan of seventy years ends when it is paid off", () => {
  const house = loans.loanNow(car({ sum: 300_000, rate: 1, pay: 500, from: "2027-01" }));
  expect(house).toMatchObject({ months: 833, end: "2096-05" });
  expect(house.ahead.at(-1)!.left).toBe(0);
});

test("a loan that takes more than a hundred years names no end", () => {
  expect(loans.loanNow(car({ sum: 300_000, rate: 1, pay: 251, from: "2027-01" })).end).toBe("");
});

test.each([[0, 1], [1, 0]])("several loans are followed from next month to the latest end", (first, second) => {
  const list = [car({ sum: 6000, pay: 200, from: "2027-01" }), car({ sum: 4800, pay: 200, from: "2027-12" })];
  const all = loans.debts([list[first], list[second]]);
  expect(all).toMatchObject({ left: 10_800, end: "2029-11" });
  expect(all.ahead[0]).toEqual({ month: "2027-01", left: 10_600 });
  expect(all.ahead.at(-1)).toEqual({ month: "2029-11", left: 0 });
  expect(all.ahead).toHaveLength(35);
});

test("a debit that is picked goes along with the loan in cents", async () => {
  const fetch = vi.fn(async () => Response.json({ ...answer(), state: answer(), result: "1" }));
  vi.stubGlobal("fetch", fetch);
  await state.sync();
  fetch.mockClear();
  await loans.putLoan(car(), { name: "Nordkredit Bank", amount: 101.5, day: "2026-12-15" });
  const [, sent] = fetch.mock.calls[0] as unknown as [string, RequestInit];
  expect(JSON.parse(String(sent.body)).command).toMatchObject({ do: "putLoan", loan: { id: "1", pay: 10000 }, now: { pay: 10000 }, debit: { name: "Nordkredit Bank", amount: 10150 } });
});
