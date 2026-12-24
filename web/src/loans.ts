import { thisMonth } from "./calendar.ts";
import type { Extra, Loan } from "./data.ts";
import { monthAfter } from "./rhythm.ts";
import { act } from "./state.ts";

const cents = (n: number) => Math.round(n * 100) / 100;
/** The monthly payment that clears a sum in so many months. */
export const paymentFor = (sum: number, rate: number, months: number) => { const r = rate / 1200; return cents(r ? (sum * r) / (1 - (1 + r) ** -months) : sum / months); };
const monthsFor = (sum: number, rate: number, pay: number) => { const r = rate / 1200; return Math.max(1, Math.ceil((r ? -Math.log(1 - (sum * r) / pay) / Math.log(1 + r) : sum / pay) - 0.03)); };
/** A payment that does not even cover the interest never ends the loan. */
export const covers = (sum: number, rate: number, pay: number) => pay > (sum * rate) / 1200;

export interface Step { month: string; left: number; interest: number; pay: number }
/** Month by month from the first payment to the last. An extra one counts after the payment of its month. */
export function stepsOf(l: Loan): Step[] {
  const steps: Step[] = [];
  const extras = [...l.extras].sort((a, b) => a.day.localeCompare(b.day));
  let left = l.sum;
  let pay = l.pay;
  for (let m = l.from; left > 0 && steps.length < 720; m = monthAfter(m)) {
    const interest = cents((left * l.rate) / 1200);
    left = left + interest <= pay * 1.02 ? 0 : cents(left + interest - pay);
    for (const e of extras.filter((x) => x.day.startsWith(m))) {
      if (left <= 0) break;
      const n = monthsFor(left, l.rate, pay);
      left = cents(Math.max(0, left - e.amount));
      if (e.mode === "less" && left > 0) pay = paymentFor(left, l.rate, n);
    }
    steps.push({ month: m, left, interest, pay });
  }
  return steps;
}
export interface LoanNow { left: number; pay: number; next: string; end: string; months: number; interest: number; share: number; ahead: Step[] }
export function loanNow(l: Loan): LoanNow {
  const steps = stepsOf(l);
  const ahead = steps.filter((s) => s.month > thisMonth());
  const last = steps.filter((s) => s.month <= thisMonth()).at(-1);
  const left = last?.left ?? l.sum;
  return { left, pay: last?.pay ?? l.pay, next: ahead[0]?.month ?? "", end: steps[steps.length - 1].month, months: ahead.length, interest: ahead.reduce((s, x) => s + x.interest, 0), share: 1 - left / l.sum, ahead };
}
export const withExtra = (l: Loan, e: Extra): Loan => ({ ...l, extras: [...l.extras, e] });

/** The contract that pays a loan follows it. One that is paid off has none. */
export function putLoan(l: Omit<Loan, "id"> & { id?: string }) {
  const now = loanNow(l as Loan);
  return act<string>({ do: "putLoan", loan: { ...l, id: l.id ?? null }, now: now.left > 0 ? { pay: now.pay, end: now.end } : null });
}
