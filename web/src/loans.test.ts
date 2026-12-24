import { beforeAll, expect, test, vi } from "vitest";
import type { Loan } from "./data.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
let loans: typeof import("./loans.ts");
beforeAll(async () => {
  vi.setSystemTime("2026-12-22T12:00");
  loans = await import("./loans.ts");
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
