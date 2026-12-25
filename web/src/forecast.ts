import { finished, today } from "./calendar.ts";
import { total } from "./data.ts";
import { state } from "./state.ts";
import { daysIn, nextDayOf } from "./periods.ts";
import { dayIn, monthAfter, nextDebit } from "./rhythm.ts";
import { homeOf, inMonth, payday, spending } from "./store.ts";

export interface Event { name: string; amount: number; contract?: string }
export interface Ahead { day: string; v: number; list: Event[] }
const DAYS = 90;

/** The balance of an account day by day: contracts, salary and transfers on their day, everything else as an even share of what is usual. */
export function ahead(id: string): Ahead[] {
  const { accounts, bookings, contracts } = state;
  const done = finished();
  // An account that is newer than the others is only usual from its own first full month on.
  const first = bookings.findLast((b) => b.account === id)?.day ?? today();
  const usual = done.filter((m) => dayIn(m, 3) >= first);
  const daily = !usual.length ? 0 : -usual.reduce((s, m) => s + total(spending(inMonth(m)).filter((b) => b.account === id && !b.contract)) / daysIn(m), 0) / usual.length;
  const end = nextDayOf(today(), DAYS);
  /** On its next day and from then on by its rhythm, whether that one is late or not. */
  const coming = (event: Event, next: string, due: string, day: number, every = 1, until = end.slice(0, 7)) => {
    const list = [{ ...event, day: next }];
    for (let m = monthAfter(due.slice(0, 7), every); m <= until && dayIn(m, day) <= end; m = monthAfter(m, every)) list.push({ ...event, day: dayIn(m, day) });
    return list;
  };
  const known = contracts.filter((c) => c.next && homeOf(c.account) === id).flatMap((c) => coming({ name: c.name, amount: -c.amount, contract: c.name }, nextDebit(c)!, c.next!, c.day, c.every, c.until));
  // A transfer that came in the last two months alike comes again.
  const [before, last] = done.slice(-2).map((m) => inMonth(m).filter((b) => b.route && !b.contract && b.account === id));
  const moves = (last ?? []).filter((b) => before.some((x) => x.name === b.name && x.amount === b.amount));
  const pay = payday();
  if (pay.amount && homeOf(pay.account) === id) known.push(...coming({ name: pay.name, amount: pay.amount }, pay.day, pay.due, Number(pay.due.slice(8))));
  let v = accounts.find((a) => a.id === id)?.balance ?? 0;
  const out: Ahead[] = [{ day: today(), v, list: [] }];
  for (let i = 1; i <= DAYS; i++) {
    const day = nextDayOf(today(), i);
    const month = day.slice(0, 7);
    const list: Event[] = known.filter((e) => e.day === day);
    for (const b of moves) if (dayIn(month, Number(b.day.slice(8))) === day) list.push({ name: b.name, amount: b.amount });
    v += total(list) - daily;
    out.push({ day, v, list });
  }
  return out;
}
