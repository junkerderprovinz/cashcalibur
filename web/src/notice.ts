import { thisMonth, today } from "./calendar.ts";
import type { Contract } from "./data.ts";
import { daysIn, nextDayOf } from "./periods.ts";
import { dayIn, monthAfter } from "./rhythm.ts";
import { state } from "./state.ts";

const lastOf = (month: string) => dayIn(month, 31);
const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
/** `by` is the last day to send it, `end` the day the contract stops. `often` when the next chance is only a month away. */
export interface Way { by?: string; end?: string; often?: boolean }
/** Reads the notice of a contract the way people write it down. Empty when it says nothing usable, null when there is nothing to cancel. */
export function wayOut(c: Pick<Contract, "notice">): Way | null {
  const s = c.notice;
  if (/letzten Rate|Abmeldung/.test(s)) return null;
  const n = Number(/(\d+) Monat/.exec(s)?.[1] ?? 0);
  const until = (day: string): Way => {
    const by = lastOf(monthAfter(day.slice(0, 7), -n));
    return by >= today() ? { by, end: day } : until(`${Number(day.slice(0, 4)) + 1}${day.slice(4)}`);
  };
  const year = thisMonth().slice(0, 4);
  if (/Jahresende/.test(s)) return until(`${year}-12-31`);
  const fixed = /zum (\d+)\. (\p{L}+)/u.exec(s);
  if (fixed && MONTHS.includes(fixed[2])) return until(`${year}-${String(MONTHS.indexOf(fixed[2]) + 1).padStart(2, "0")}-${fixed[1].padStart(2, "0")}`);
  if (/Monatsende/.test(s)) return { by: lastOf(thisMonth()), end: lastOf(monthAfter(thisMonth(), n)), often: true };
  const day = /zum (\d+)\. des Vormonats/.exec(s)?.[1];
  if (day) {
    const month = dayIn(thisMonth(), Number(day)) >= today() ? thisMonth() : monthAfter(thisMonth());
    return { by: dayIn(month, Number(day)), end: lastOf(month), often: true };
  }
  if (/jederzeit/.test(s)) return { end: n ? nextDayOf(today(), 30 * n + 1) : today(), often: true };
  return {};
}
/** Chances that only come once a year or so, the closest first. */
export const deadlines = () => state.contracts.flatMap((c) => { const w = wayOut(c); return w?.by && !w.often && !c.until ? [{ c, by: w.by, end: w.end! }] : []; }).sort((a, b) => a.by.localeCompare(b.by));

/** Moves a day by days or, as in "3m", by months. The 31st becomes the last day of a shorter month. */
export function shift(day: string, by: string, sign: 1 | -1) {
  if (!by.endsWith("m")) return nextDayOf(day, sign * Number(by));
  const month = monthAfter(day.slice(0, 7), sign * parseInt(by));
  return `${month}-${String(Math.min(Number(day.slice(8)), daysIn(month))).padStart(2, "0")}`;
}
