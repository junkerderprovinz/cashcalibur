import { afterEach, describe, expect, test, vi } from "vitest";
import type { Contract, Loan } from "./data.ts";
import { answer } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.setSystemTime("2026-12-22T12:00");
const loans = await import("./loans.ts");
const state = await import("./state.ts");
afterEach(() => state.forget());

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

test("loans are followed for a hundred years at most", () => {
  const all = loans.debts([car(), car({ id: "2", sum: 100, from: "9990-01" })]);
  expect(all).toMatchObject({ left: 700, end: "9990-01" });
  expect(all.ahead).toHaveLength(1200);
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

describe("a loan whose contract still waits for a debit", () => {
  /** The loan with a contract that is next debited on this day. */
  async function paidBy(l: Loan, next: string | undefined, more: Partial<Contract> = {}) {
    const contract = { id: "7", name: l.name, amount: l.pay * 100, day: 27, next, category: null, from: l.from, notice: "", remind: false, account: "1", ...more };
    vi.stubGlobal("fetch", async () => Response.json(answer({ today: "2026-12-22", contracts: [contract], loans: [{ ...l, sum: l.sum * 100, pay: l.pay * 100 }] })));
    await state.sync();
    return loans.loanNow(state.state.loans[0]);
  }
  const extra = { day: "2026-12-10", amount: 300 };
  const last = () => car({ sum: 600 });
  const sent = async (l: Loan) => {
    const post = vi.fn(async (_path: string, _init: RequestInit) => Response.json({ result: "1", state: answer({ rev: 2 }) }));
    vi.stubGlobal("fetch", post);
    await loans.putLoan(l);
    return JSON.parse(post.mock.calls[0][1].body as string).command.now;
  };

  test("still owes that rate", async () => {
    expect(await paidBy(car(), "2026-12-27")).toMatchObject({ left: 700, months: 7, next: "2026-12", end: "2027-06" });
    expect(await paidBy(car(), "2027-01-27")).toMatchObject({ left: 600, months: 6, next: "2027-01", end: "2027-06" });
  });
  test("owes the rate of the month before while that one is late", async () => {
    expect(await paidBy(car(), "2026-11-30")).toMatchObject({ left: 800, months: 8, next: "2026-11" });
  });
  test("goes by the calendar until its first debit is known", async () => {
    expect(await paidBy(car(), "2026-12-27", { account: undefined })).toMatchObject({ left: 600, months: 6 });
  });
  test("keeps its contract until the last rate has gone off", async () => {
    expect(await paidBy(last(), "2026-12-27")).toMatchObject({ left: 100, months: 1, end: "2026-12" });
    expect(await sent({ ...state.state.loans[0], name: "Kombi" })).toEqual({ pay: 10000, end: "2026-12" });
    expect(await paidBy(last(), undefined)).toMatchObject({ left: 0, months: 0 });
    expect(await sent(state.state.loans[0])).toBeNull();
  });
  test("takes off an extra payment at once", async () => {
    await paidBy(car(), "2026-12-27");
    expect(loans.loanNow(loans.withExtra(car(), { ...extra, mode: "sooner" }))).toMatchObject({ left: 400, end: "2027-03", months: 4 });
    expect(loans.loanNow(loans.withExtra(car(), { ...extra, mode: "less" }))).toMatchObject({ left: 400, end: "2027-06", pay: 50 });
  });
  test("is paid off by an extra payment of everything", async () => {
    await paidBy(car(), "2026-12-27");
    const over = loans.withExtra(car(), { day: "2026-12-22", amount: 700, mode: "less" });
    expect(loans.loanNow(over)).toMatchObject({ left: 0, months: 0, next: "" });
    expect(await sent(over)).toBeNull();
  });
  test("shows the running month among those ahead", async () => {
    await paidBy(car(), "2026-12-27");
    expect(loans.debts([car(), car({ id: "2", name: "Haus", from: "2027-01" })])).toMatchObject({ left: 1900, ahead: [{ month: "2026-12", left: 1800 }, { month: "2027-01", left: 1600 }, ...Array(11).fill(expect.anything())] });
  });
});
