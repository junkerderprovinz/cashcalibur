import { finished, today } from "./calendar.ts";
import { isDue, total } from "./data.ts";
import { state } from "./state.ts";
import { daysIn, nextDayOf } from "./periods.ts";
import { dayIn } from "./rhythm.ts";
import { inMonth, mainAccount, payday, spending } from "./store.ts";

export interface Event { name: string; amount: number; contract?: string }
export interface Ahead { day: string; v: number; list: Event[] }
const DAYS = 90;

/** The balance of an account day by day: contracts, salary and transfers on their day, everything else as an even share of what is usual. */
export function ahead(id: string): Ahead[] {
  const { accounts, bookings, contracts } = state;
  const done = finished();
  const daily = !done.length ? 0 : -done.reduce((s, m) => s + total(spending(inMonth(m)).filter((b) => b.account === id && !b.contract)) / daysIn(m), 0) / done.length;
  const main = mainAccount()?.id;
  const home = (name: string) => bookings.find((b) => b.contract === name)?.account ?? main;
  const mine = contracts.filter((c) => home(c.name) === id);
  // A transfer that came in the last two months alike comes again.
  const [before, last] = done.slice(-2).map((m) => inMonth(m).filter((b) => b.route && b.account === id));
  const moves = (last ?? []).filter((b) => before.some((x) => x.name === b.name && x.amount === b.amount));
  const pay = payday();
  let v = accounts.find((a) => a.id === id)?.balance ?? 0;
  const out: Ahead[] = [{ day: today(), v, list: [] }];
  for (let i = 1; i <= DAYS; i++) {
    const day = nextDayOf(today(), i);
    const month = day.slice(0, 7);
    const list: Event[] = mine.filter((c) => isDue(c, month) && dayIn(month, c.day) === day).map((c) => ({ name: c.name, amount: -c.amount, contract: c.name }));
    for (const b of moves) if (dayIn(month, Number(b.day.slice(8))) === day) list.push({ name: b.name, amount: b.amount });
    if (pay.account === id && day >= pay.day && dayIn(month, Number(pay.day.slice(8))) === day) list.push({ name: pay.name, amount: pay.amount });
    v += total(list) - daily;
    out.push({ day, v, list });
  }
  return out;
}
