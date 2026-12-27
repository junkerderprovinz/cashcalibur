import { thisMonth } from "./calendar.ts";
import { total, type Debit, type Extra, type Loan } from "./data.ts";
import { monthAfter } from "./rhythm.ts";
import { act, state } from "./state.ts";

const cents = (n: number) => Math.round(n * 100) / 100;
/** The monthly payment that clears a sum in so many months. */
export const paymentFor = (sum: number, rate: number, months: number) => { const r = rate / 1200; return cents(r ? (sum * r) / (1 - (1 + r) ** -months) : sum / months); };
const monthsFor = (sum: number, rate: number, pay: number) => { const r = rate / 1200; return Math.max(1, Math.ceil((r ? -Math.log(1 - (sum * r) / pay) / Math.log(1 + r) : sum / pay) - 0.03)); };
/** A payment that does not even cover the interest never ends the loan. */
export const covers = (sum: number, rate: number, pay: number) => pay > (sum * rate) / 1200;

const CENTURY = 1200;
export interface Step { month: string; left: number; interest: number; pay: number }
/** Month by month from the first payment to the last, and what was owed before it. An extra one counts after the payment of its month. */
function stepsOf(l: Loan) {
  const steps: Step[] = [];
  const extras = [...l.extras].sort((a, b) => a.day.localeCompare(b.day));
  let left = l.sum;
  let pay = l.pay;
  const payExtra = (list: Extra[]) => {
    for (const e of list) {
      if (left <= 0) break;
      const n = monthsFor(left, l.rate, pay);
      left = cents(Math.max(0, left - e.amount));
      if (e.mode === "less" && left > 0) pay = paymentFor(left, l.rate, n);
    }
  };
  payExtra(extras.filter((e) => e.day < l.from));
  const start = { left, pay };
  for (let m = l.from; left > 0 && steps.length < CENTURY; m = monthAfter(m)) {
    const interest = cents((left * l.rate) / 1200);
    left = left + interest <= pay * 1.02 ? 0 : cents(left + interest - pay);
    payExtra(extras.filter((e) => e.day.startsWith(m)));
    steps.push({ month: m, left, interest, pay });
  }
  return { start, steps };
}
/** The first month whose payment has not gone off yet. The contract knows, once it has had a debit, and a late one can belong to the month before. */
function openFrom(l: Loan) {
  const name = state.loans.find((x) => x.id === l.id)?.name ?? l.name;
  const next = state.contracts.find((c) => c.name === name && c.account)?.next?.slice(0, 7);
  const after = monthAfter(thisMonth());
  const open = next && next < after ? next : after;
  return open > l.from ? open : l.from;
}
/** `end` is empty when the loan is not paid off within a hundred years. */
export interface LoanNow { left: number; pay: number; next: string; end: string; months: number; interest: number; share: number; ahead: Step[] }
export function loanNow(l: Loan): LoanNow {
  const { start, steps } = stepsOf(l);
  const open = openFrom(l);
  const before = steps.filter((s) => s.month < open).at(-1) ?? start;
  // An extra payment is there at once, even while the payment of its month is still to come.
  const left = cents(Math.max(0, before.left - total(l.extras.filter((e) => e.day >= open))));
  const { pay } = steps.filter((s) => s.month <= thisMonth()).at(-1) ?? start;
  const ahead = left ? steps.filter((s) => s.month >= open) : [];
  const end = steps.at(-1);
  return { left, pay, next: ahead[0]?.month ?? "", end: end?.left ? "" : (end?.month ?? ""), months: ahead.length, interest: ahead.reduce((s, x) => s + x.interest, 0), share: 1 - left / l.sum, ahead };
}
export const withExtra = (l: Loan, e: Extra): Loan => ({ ...l, extras: [...l.extras, e] });

/** All loans together: what is left at the end of each month until the last one is paid or a hundred years are over. The running month counts while a payment of it is still to come. */
export function debts(loans: Loan[]) {
  const all = loans.map(loanNow).filter((n) => n.left > 0);
  const end = all.reduce((last, n) => (n.end > last ? n.end : last), "");
  const months: string[] = [];
  const open = all.some((n) => n.next && n.next <= thisMonth());
  for (let m = open ? thisMonth() : monthAfter(thisMonth()); m <= end && months.length < CENTURY; m = monthAfter(m)) months.push(m);
  const leftIn = (n: LoanNow, month: string) => n.ahead.find((x) => x.month === month)?.left ?? (n.end < month ? 0 : n.left);
  return {
    left: all.reduce((s, n) => s + n.left, 0), pay: all.reduce((s, n) => s + n.pay, 0), end,
    ahead: months.map((month) => ({ month, left: all.reduce((s, n) => s + leftIn(n, month), 0) })),
  };
}

/** The contract that pays a loan follows it. One that is paid off has none. `debit` is the one the user has picked for it. */
export function putLoan(l: Omit<Loan, "id"> & { id?: string }, debit?: Debit) {
  const now = loanNow(l as Loan);
  return act<string>({ do: "putLoan", loan: { ...l, id: l.id ?? null }, now: now.left > 0 ? { pay: now.pay, end: now.end } : null, debit });
}
