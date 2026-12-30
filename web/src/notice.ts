import { thisMonth, today } from "./calendar.ts";
import type { Contract } from "./data.ts";
import { language, locale, plural, t, type Message } from "./i18n.ts";
import { daysIn, lastOf, nextDayOf } from "./periods.ts";
import { dayIn, monthAfter } from "./rhythm.ts";
import { state } from "./state.ts";

const MONTHS = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
/** How a notice is stored, whatever language the app speaks. */
const STORED: Record<string, [one: string, many: string]> = { d: ["Tag", "Tage"], w: ["Woche", "Wochen"], m: ["Monat", "Monate"] };
const SAID: Record<string, [one: Message, many: Message]> = { d: ["1 day", "{n} days"], w: ["1 week", "{n} weeks"], m: ["1 month", "{n} months"] };
const CENTURY: Record<string, number> = { d: 36_500, w: 5200, m: 1200 };
/** The period of a notice such as "6 Wochen zum Jahresende", as in "6w". None that is longer than a hundred years can be reckoned with. */
function periodIn(s: string) {
  const [, n, word] = /(\d+) (Tag|Woche|Monat)/.exec(s) ?? [];
  if (!n) return "0m";
  const unit = word[0].replace("T", "d").toLowerCase();
  return Number(n) <= CENTURY[unit] ? `${Number(n)}${unit}` : undefined;
}
/** A period such as "6w" in words. */
export const spellPeriod = (period: string) => { const n = parseInt(period); return plural(n, ...SAID[period.slice(-1)], { n }); };
const storedPeriod = (period: string) => { const n = parseInt(period); return `${n} ${STORED[period.slice(-1)][n === 1 ? 0 : 1]}`; };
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
const ahead = (end: string, period: string) => (period.endsWith("m") && end === lastOf(end.slice(0, 7)) ? lastOf(monthAfter(end.slice(0, 7), -parseInt(period))) : shift(end, period, -1));
/** The last day to cancel to the end of the minimum term. Unknown while its notice does not say how long before that is. */
const termBy = (c: Out) => { const end = termEnd(c); const known = readNotice(c.notice); return end && known ? ahead(end, known.ahead) : undefined; };

/** `by` is the last day to send it, `end` the day the contract stops. `often` when the next chance is only a month away. */
export interface Way { by?: string; end?: string; often?: boolean }
/** Reads the notice of a contract the way people write it down, which counts once its minimum term is over or can no longer be cancelled to. Empty when it says nothing usable, null when there is nothing to cancel. */
export function wayOut(c: Out): Way | null {
  const s = c.notice;
  if (/letzten Rate|Abmeldung/.test(s)) return null;
  const period = periodIn(s);
  if (!period) return {};
  const term = openTerm(c);
  if (term) {
    const by = termBy(c);
    if (!by) return {};
    if (by >= today() || c.until === term.slice(0, 7)) return { by, end: term };
  }
  const until = (day: string): Way => {
    const by = ahead(day, period);
    return by >= today() ? { by, end: day } : until(`${Number(day.slice(0, 4)) + 1}${day.slice(4)}`);
  };
  const year = thisMonth().slice(0, 4);
  if (/Jahresende/.test(s)) return until(`${year}-12-31`);
  const fixed = fixedDay(s);
  if (fixed) return until(`${year}-${fixed}`);
  if (/Monatsende/.test(s)) {
    let end = lastOf(thisMonth());
    while (ahead(end, period) < today()) end = lastOf(monthAfter(end.slice(0, 7)));
    return { by: ahead(end, period), end, often: true };
  }
  const day = /zum (\d+)\. des Vormonats/.exec(s)?.[1];
  if (day) {
    const month = dayIn(thisMonth(), Number(day)) >= today() ? thisMonth() : monthAfter(thisMonth());
    return { by: dayIn(month, Number(day)), end: lastOf(month), often: true };
  }
  if (/jederzeit/i.test(s)) return { end: shift(today(), period, 1), often: true };
  return {};
}
/** The last month of a contract that is cancelled today. Unknown while its notice period is. */
export const lastMonth = (c: Out) => wayOut(c)?.end?.slice(0, 7);

/** A period such as "3m" to any day, to the end of a month or a year, or to a day of the year such as "03-15". */
export interface Notice { ahead: string; end: string }
const capital = (s: string) => s[0].toUpperCase() + s.slice(1);
export const spellMonths = (n: number) => spellPeriod(`${n}m`);
function storedEnd(end: string) {
  const [month, day] = end.split("-").map(Number);
  return { any: "jederzeit", month: "zum Monatsende", year: "zum Jahresende" }[end] ?? `zum ${day}. ${MONTHS[month - 1]}`;
}
function spellEnd(end: string) {
  const [month, day] = end.split("-").map(Number);
  return { any: t("at any time"), month: t("to the end of the month"), year: t("to the end of the year") }[end] ?? t("to {day} {month}", { day, month: new Date(2024, month - 1).toLocaleDateString(locale, { month: "long" }) });
}
const joinNotice = ({ ahead, end }: Notice, period: string, till: string) => (parseInt(ahead) ? `${period}${end === "any" ? "," : ""} ${till}` : capital(till));
/** A notice as it is stored, which the server reads too. */
export const spellNotice = (n: Notice) => joinNotice(n, storedPeriod(n.ahead), storedEnd(n.end));
/** A stored notice in the language of the app. One that says more than can be picked stays as it is. */
export function sayNotice(stored: string) {
  const n = language === "de" ? undefined : readNotice(stored);
  return n && spellNotice(n) === stored ? joinNotice(n, spellPeriod(n.ahead), spellEnd(n.end)) : stored;
}
/** What the notice of a contract says, which holds only for the time after a minimum term that still runs. */
export function noticeOf(c: Out) {
  const known = openTerm(c) && readNotice(c.notice);
  if (!known) return sayNotice(c.notice);
  const end = spellEnd(known.end);
  return parseInt(known.ahead) ? t("{period}, then {end}", { period: spellPeriod(known.ahead), end }) : t("Then {end}", { end });
}
/** Undefined for what cannot be picked, such as "bis zum 10. des Vormonats". */
export function readNotice(s: string): Notice | undefined {
  const end = /Jahresende/.test(s) ? "year" : /Monatsende/.test(s) ? "month" : /jederzeit/i.test(s) ? "any" : fixedDay(s);
  const ahead = periodIn(s);
  return end && ahead ? { ahead, end } : undefined;
}
/** Chances that only come once a year or so, the closest first. */
export const deadlines = () => state.contracts.flatMap((c) => { const w = wayOut(c); return w?.by && !w.often && !c.until ? [{ c, by: w.by, end: w.end! }] : []; }).sort((a, b) => a.by.localeCompare(b.by));

const AHEAD = ["7", "14", "1m", "2m"];
const LATER = ["1m", "3m", "6m", "12m"];
/** When the reminder comes, where a sign marks a time of the user's own, as in "-3w" before a deadline and "+5m" without one: before the last day to cancel in `by`, or without one some time after it was asked for. `sent` once its day has gone by. */
export function reminderOf(c: Out & Pick<Contract, "remindIn" | "remindFrom">) {
  const way = wayOut(c);
  const by = way?.often ? undefined : way?.by;
  const own = (sign: string) => (c.remindIn?.startsWith(sign) ? c.remindIn : undefined);
  const before = own("-") ?? AHEAD.find((id) => id === c.remindIn) ?? "1m";
  const choices = by ? AHEAD : LATER;
  const at = by ? before : (own("+") ?? LATER.find((id) => id === c.remindIn) ?? "3m");
  const from = c.remindFrom ?? today();
  const missed = termBy(c);
  // One that was asked for in time for the end of the term does not come again after it.
  const about = by ?? (missed && from <= missed ? missed : undefined);
  const day = about ? shift(about, before.replace("-", ""), -1) : shift(from, at, 1);
  // One that is asked for after its day goes out at once.
  return { by, choices, at, day, sent: day < today() && c.remindFrom !== today() };
}

/** Moves a day by days or, as in "2w" and "3m", by weeks or months. The 31st becomes the last day of a shorter month. */
export function shift(day: string, by: string, sign: 1 | -1) {
  if (!by.endsWith("m")) return nextDayOf(day, sign * parseInt(by) * (by.endsWith("w") ? 7 : 1));
  const month = monthAfter(day.slice(0, 7), sign * parseInt(by));
  return `${month}-${String(Math.min(Number(day.slice(8)), daysIn(month))).padStart(2, "0")}`;
}
