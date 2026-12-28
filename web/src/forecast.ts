import { finished, thisMonth, today } from "./calendar.ts";
import { moved, type Account, type Booking, type Expected } from "./data.ts";
import { state } from "./state.ts";
import { daysIn, nextDayOf } from "./periods.ts";
import { dayIn, monthAfter, nextDebit } from "./rhythm.ts";
import { contractOf, effect, homeOf, inMonth, nameOfBooking, payday, spending } from "./store.ts";

export type Event = Pick<Expected, "name" | "amount" | "category" | "sub" | "contract">;
export interface Ahead { day: string; v: number; list: Event[] }
const DAYS = 90;

/** What a bank has dated ahead. The balance holds it already. */
export const later = (a: Account) => state.bookings.filter((b) => b.account === a.id && b.day > today());
const effects = (a: Account, list: Parameters<typeof effect>[1][]) => list.reduce((sum, b) => sum + effect(a, b), 0);
export const balanceToday = (a: Account) => a.balance - effects(a, later(a));
/** The balance at the end of each day of the running month, with what is still expected. */
export function monthOn(a: Account) {
  const first = `${thisMonth()}-01`;
  const booked = state.bookings.filter((b) => b.account === a.id && b.day >= first);
  const list = [...booked, ...state.upcoming.filter((u) => homeOf(u.account) === a.id)];
  let v = a.balance - effects(a, booked);
  return Array.from({ length: daysIn(thisMonth()) }, (_, i) => {
    const day = nextDayOf(first, i);
    const mine = list.filter((b) => b.day === day);
    v += effects(a, mine);
    return { day, v, list: mine };
  });
}

/** The balance of an account day by day: contracts, salary and transfers on their day, everything else as an even share of what is usual. */
export function ahead(a: Account): Ahead[] {
  const { bookings, contracts } = state;
  const { id } = a;
  const done = finished();
  // An account that is newer than the others is only usual from its own first full month on.
  const first = bookings.findLast((b) => b.account === id)?.day ?? today();
  const usual = done.filter((m) => dayIn(m, 3) >= first);
  const daily = !usual.length ? 0 : -usual.reduce((s, m) => s + moved(spending(inMonth(m)).filter((b) => b.account === id && !contractOf(b))) / daysIn(m), 0) / usual.length;
  const end = nextDayOf(today(), DAYS);
  /** On its next day and from then on by its rhythm, whether that one is late or not. */
  const coming = (event: Event, next: string, due: string, day: number, every = 1, until = end.slice(0, 7)) => {
    const list = [{ ...event, day: next }];
    for (let m = monthAfter(due.slice(0, 7), every); m <= until && dayIn(m, day) <= end; m = monthAfter(m, every)) list.push({ ...event, day: dayIn(m, day) });
    return list;
  };
  const known = contracts.filter((c) => c.next && homeOf(c.account) === id).flatMap((c) => coming({ name: c.name, amount: -c.amount, category: c.category, sub: c.sub, contract: c.name }, nextDebit(c)!, c.next!, c.day, c.every, c.until));
  const keyOf = (b: Booking) => `${b.amount}|${b.name}`;
  const keysOf = (list: Booking[]) => new Set(list.filter((b) => b.account === id).map(keyOf));
  // A transfer that came in the last two months alike comes again.
  const [before, last] = done.slice(-2).map((m) => inMonth(m).filter((b) => b.route && !b.contract && b.account === id));
  const often = keysOf(before ?? []);
  const moves = (last ?? []).filter((b) => often.has(keyOf(b)));
  const pay = payday();
  if (pay.amount && homeOf(pay.account) === id) known.push(...coming(pay, pay.day, pay.due, Number(pay.due.slice(8))));
  const dated = later(a);
  let v = balanceToday(a);
  const out: Ahead[] = [{ day: today(), v, list: [] }];
  let month = "";
  let there = new Set<string>();
  for (let i = 1; i <= DAYS; i++) {
    const day = nextDayOf(today(), i);
    if (!month || !day.startsWith(month)) {
      month = day.slice(0, 7);
      there = keysOf(inMonth(month));
    }
    const list: Event[] = [...dated.filter((b) => b.day === day).map((b) => ({ ...b, name: nameOfBooking(b), amount: effect(a, b) })), ...known.filter((e) => e.day === day)];
    list.push(...moves.filter((b) => dayIn(month, Number(b.day.slice(8))) === day && !there.has(keyOf(b))));
    v += moved(list) - daily;
    out.push({ day, v, list });
  }
  return out;
}
