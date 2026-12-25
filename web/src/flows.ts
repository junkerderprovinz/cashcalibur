import { finished, today } from "./calendar.ts";
import { CASH } from "./catalog.ts";
import { INCOME, total, type Booking } from "./data.ts";
import { state } from "./state.ts";
import { before, daysOfRange, monthCount, monthOf, monthRange, running, type Range } from "./periods.ts";
import { bookedIn, bookingsIn, contractOf, inMonth, kindOf, middle, placeOf, spending, spentIn, typeOf, usual } from "./store.ts";

/** Days still to come count with what is due then, or the running month would look as if no salary came in. */
function whole(r: Range) {
  const known = new Set(state.contracts.map((c) => c.name));
  const ahead = state.upcoming.filter((b) => b.day >= r.from && b.day <= r.to && (!b.contract || known.has(b.contract)));
  return [...bookingsIn(r), ...ahead.map((b) => { const { category, sub } = placeOf(b); return { ...b, category, sub }; })];
}

export interface Part { name: string | null; sum: number }
/** `back` is what categories got back beyond their spending, `own` what had to come from savings. With the income they make up `spent`, `saved` and `left`. */
export interface Flow { income: number; back: number; own: number; spent: Part[]; out: number; fixed: number; saved: number; left: number }
export const spentAll = (r: Range) => -total(spending(bookedIn(r)));
/** What was put aside, less what came back, as seen from the everyday accounts. A depot that buys counts as one of those, with its purchases as savings. */
export function savedIn(list: Booking[]) {
  const buying = new Set(state.bookings.filter((b) => b.amount < 0 && kindOf(b.category) === "save").map((b) => b.account));
  const keeps = new Map(state.accounts.map((a) => [a.id, ["sparen", "krypto", "depot"].includes(typeOf(a)) && !buying.has(a.id)]));
  const aside = (b: Booking) => {
    if (keeps.get(b.account)) return false;
    if (kindOf(b.category) !== "move") return kindOf(b.category) === "save";
    const other = b.route?.find((id) => id !== b.account);
    return b.sub !== CASH && (!other || keeps.get(other) !== false);
  };
  return -total(list.filter(aside));
}
/** Where the money came from and went. */
export function flowOf(r: Range): Flow {
  const list = whole(r);
  const parts = [...Map.groupBy(spending(list), (b) => b.category)].map(([name, bookings]) => ({ name, sum: -total(bookings) }));
  const spent = parts.filter((p) => p.sum > 0).sort((a, b) => b.sum - a.sum);
  const back = parts.reduce((s, p) => s + Math.max(0, -p.sum), 0);
  const income = total(list.filter((b) => b.category === INCOME));
  const out = -total(spending(list));
  const saved = savedIn(list);
  const fixed = Math.max(0, Math.min(out, -total(spending(list).filter(contractOf))));
  const left = Math.round((income - out - saved) * 100) / 100;
  return { income, back, own: Math.max(0, -saved) + Math.max(0, -left), spent, out, fixed, saved, left };
}

/** What had been spent by the end of each day, up to today. */
export function course(r: Range, list: Booking[] = spending(bookingsIn(r)), sign = -1) {
  let sum = 0;
  return daysOfRange(r).filter((d) => d <= today()).map((d) => (sum += sign * total(list.filter((b) => b.day === d))));
}
/** The same for an ordinary month: the average of the finished ones, without the month it is compared with. Empty while there are none. */
export function ordinary(month: string) {
  const others = finished().filter((m) => m !== month).map((m) => course(monthRange(m)));
  if (!others.length) return [];
  return daysOfRange(monthRange(month)).map((_, i) => others.reduce((s, c) => s + (c[i] ?? c[c.length - 1]), 0) / others.length);
}

/** Each category against what it usually costs in a month, or against the stretch before, then per month. */
export function changes(r: Range) {
  const month = monthOf(r);
  const names = state.categories.filter((c) => !c.kind).map((c) => c.name);
  const sorted = (more: (name: string) => number) => names.map((name) => ({ name, more: more(name) })).filter((c) => Math.abs(c.more) >= 10).sort((a, b) => Math.abs(b.more) - Math.abs(a.more));
  if (!month) {
    const past = before(r);
    return past ? sorted((n) => spentIn(n, r) / monthCount(r) - spentIn(n, past) / monthCount(past)) : [];
  }
  if (!finished().length) return [];
  if (!running(r)) return sorted((n) => spentIn(n, r) - usual(n)!);
  const till = Number(today().slice(8));
  const until = (m: string, name: string) => -total(spending(inMonth(m)).filter((b) => b.category === name && Number(b.day.slice(8)) <= till));
  return sorted((n) => { return until(month, n) - middle(finished().map((m) => until(m, n)))!; });
}

/** Spending by day without contracts, which would drown every other day. */
export function byDay(r: Range) {
  const list = spending(bookedIn(r)).filter((b) => !contractOf(b));
  return daysOfRange(r).map((day) => {
    const mine = list.filter((b) => b.day === day);
    return { day, sum: Math.max(0, -total(mine)), list: mine };
  });
}
