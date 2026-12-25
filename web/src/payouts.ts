import { thisMonth, today } from "./calendar.ts";
import { total, type Position } from "./data.ts";
import { monthAfter } from "./rhythm.ts";
import { state } from "./state.ts";
import { active, isDepot, positionsOf } from "./store.ts";

export const thisYear = () => today().slice(0, 4);
const payouts = (during: string, among?: Position[]) => state.bookings.filter((b) => b.position && b.day.startsWith(during) && (!among || among.some((p) => p.id === b.position)));
/** What shares have paid out during a year or a month. */
export const paid = (during = thisYear(), among?: Position[]) => total(payouts(during, among));

/** The next month something is paid out, with what today's pieces would bring. The running month counts until its payout is there. */
export function nextPayout(among: Position[] = active().flatMap(positionsOf)) {
  const held = among.filter((p) => p.pieces);
  for (let m = thisMonth(), i = 0; i <= 12; m = monthAfter(m), i++) {
    const list = held.filter((p) => p.pays.months.includes(Number(m.slice(5))) && (i > 0 || paid(m, [p]) <= 0));
    if (list.length) return { month: m, sum: list.reduce((s, p) => s + p.pieces * p.pays.each, 0) };
  }
  return null;
}

/** The depot that paid the most this year. One in use goes before the archived ones. */
export const bestDepot = () => state.accounts.filter(isDepot).map((a) => ({ a, sum: paid(thisYear(), positionsOf(a)) })).sort((x, y) => Number(!!x.a.archived) - Number(!!y.a.archived) || y.sum - x.sum)[0]?.a;
