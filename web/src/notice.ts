import { thisMonth, today } from "./calendar.ts";
import type { Contract } from "./data.ts";
import { daysIn, lastOf, nextDayOf } from "./periods.ts";
import { dayIn, monthAfter } from "./rhythm.ts";
import { state } from "./state.ts";

const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
const monthsIn = (s: string) => Number(/(\d+) Monat/.exec(s)?.[1] ?? 0);
/** The day of a year in "zum 15. März", as "03-15". */
function fixedDay(s: string) {
  const [, day, month] = /zum (\d+)\. (\p{L}+)/iu.exec(s) ?? [];
  return MONTHS.includes(month) ? `${String(MONTHS.indexOf(month) + 1).padStart(2, "0")}-${day.padStart(2, "0")}` : undefined;
}
type Term = Pick<Contract, "start" | "term">;
type Out = Pick<Contract, "notice" | "until"> & Term;
/** The last day of the minimum term. A year from the 15th of March ends on the 14th. */
export function termEnd({ start, term }: Term) {
  if (!start || !term) return;
  const [month, day] = [monthAfter(start.slice(0, 7), term), Number(start.slice(8))];
  return day > daysIn(month) ? lastOf(month) : nextDayOf(dayIn(month, day), -1);
}
/** The last day of a minimum term that has not run out. */
export const openTerm = (c: Term) => { const end = termEnd(c); return end && end >= today() ? end : undefined; };
/** The last day to cancel a contract that is to stop on `end`. */
const ahead = (end: string, months: number) => (end === lastOf(end.slice(0, 7)) ? lastOf(monthAfter(end.slice(0, 7), -months)) : shift(end, `${months}m`, -1));
/** The last day to cancel to the end of the minimum term. Unknown while its notice does not say how long before that is. */
const termBy = (c: Out) => { const end = termEnd(c); return end && readNotice(c.notice) ? ahead(end, monthsIn(c.notice)) : undefined; };

/** `by` is the last day to send it, `end` the day the contract stops. `often` when the next chance is only a month away. */
export interface Way { by?: string; end?: string; often?: boolean }
/** Reads the notice of a contract the way people write it down, which counts once its minimum term is over or can no longer be cancelled to. Empty when it says nothing usable, null when there is nothing to cancel. */
export function wayOut(c: Out): Way | null {
  const s = c.notice;
  if (/letzten Rate|Abmeldung/.test(s)) return null;
  const n = monthsIn(s);
  const term = openTerm(c);
  if (term) {
    const by = termBy(c);
    if (!by) return {};
    if (by >= today() || c.until === term.slice(0, 7)) return { by, end: term };
  }
  const until = (day: string): Way => {
    const by = ahead(day, n);
    return by >= today() ? { by, end: day } : until(`${Number(day.slice(0, 4)) + 1}${day.slice(4)}`);
  };
  const year = thisMonth().slice(0, 4);
  if (/Jahresende/.test(s)) return until(`${year}-12-31`);
  const fixed = fixedDay(s);
  if (fixed) return until(`${year}-${fixed}`);
  if (/Monatsende/.test(s)) return { by: lastOf(thisMonth()), end: lastOf(monthAfter(thisMonth(), n)), often: true };
  const day = /zum (\d+)\. des Vormonats/.exec(s)?.[1];
  if (day) {
    const month = dayIn(thisMonth(), Number(day)) >= today() ? thisMonth() : monthAfter(thisMonth());
    return { by: dayIn(month, Number(day)), end: lastOf(month), often: true };
  }
  if (/jederzeit/i.test(s)) return { end: shift(today(), `${n}m`, 1), often: true };
  return {};
}
/** The last month of a contract that is cancelled today. Unknown while its notice period is. */
export const lastMonth = (c: Out) => wayOut(c)?.end?.slice(0, 7);

/** So many months to any day, to the end of a month or a year, or to a day of the year such as "03-15". */
export interface Notice { months: number; end: string }
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
export const spellMonths = (n: number) => `${n} ${n === 1 ? "Monat" : "Monate"}`;
function spellEnd(end: string) {
  const [month, day] = end.split("-").map(Number);
  return { any: "jederzeit", month: "zum Monatsende", year: "zum Jahresende" }[end] ?? `zum ${day}. ${MONTHS[month - 1]}`;
}
export const spellNotice = ({ months, end }: Notice) => (months ? `${spellMonths(months)}${end === "any" ? "," : ""} ${spellEnd(end)}` : capital(spellEnd(end)));
/** What the notice of a contract says, which holds only for the time after a minimum term that still runs. */
export function noticeOf(c: Out) {
  const known = openTerm(c) && readNotice(c.notice);
  if (!known) return c.notice;
  return known.months ? `${spellMonths(known.months)}, danach ${spellEnd(known.end)}` : `Danach ${spellEnd(known.end)}`;
}
/** Undefined for what cannot be picked, such as "bis zum 10. des Vormonats". */
export function readNotice(s: string): Notice | undefined {
  const end = /Jahresende/.test(s) ? "year" : /Monatsende/.test(s) ? "month" : /jederzeit/i.test(s) ? "any" : fixedDay(s);
  return end ? { months: monthsIn(s), end } : undefined;
}
/** Chances that only come once a year or so, the closest first. */
export const deadlines = () => state.contracts.flatMap((c) => { const w = wayOut(c); return w?.by && !w.often && !c.until ? [{ c, by: w.by, end: w.end! }] : []; }).sort((a, b) => a.by.localeCompare(b.by));

const AHEAD = ["7", "14", "1m", "2m"];
const LATER = ["1m", "3m", "6m", "12m"];
/** When the reminder comes: before the last day to cancel in `by`, or without one some time after it was asked for. `sent` once its day has gone by. */
export function reminderOf(c: Out & Pick<Contract, "remindIn" | "remindFrom">) {
  const way = wayOut(c);
  const by = way?.often ? undefined : way?.by;
  const before = AHEAD.find((id) => id === c.remindIn) ?? "1m";
  const choices = by ? AHEAD : LATER;
  const at = by ? before : (LATER.find((id) => id === c.remindIn) ?? "3m");
  const from = c.remindFrom ?? today();
  const missed = termBy(c);
  // One that was asked for in time for the end of the term does not come again after it.
  const about = by ?? (missed && from <= missed ? missed : undefined);
  const day = about ? shift(about, before, -1) : shift(from, at, 1);
  // One that is asked for after its day goes out at once.
  return { by, choices, at, day, sent: day < today() && c.remindFrom !== today() };
}

/** Moves a day by days or, as in "3m", by months. The 31st becomes the last day of a shorter month. */
export function shift(day: string, by: string, sign: 1 | -1) {
  if (!by.endsWith("m")) return nextDayOf(day, sign * Number(by));
  const month = monthAfter(day.slice(0, 7), sign * parseInt(by));
  return `${month}-${String(Math.min(Number(day.slice(8)), daysIn(month))).padStart(2, "0")}`;
}
