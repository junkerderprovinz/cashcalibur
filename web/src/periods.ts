import { history, thisMonth, today } from "./calendar.ts";
import { daysBetween, monthName, tinyDay } from "./format.ts";

const pad = (n: number) => String(n).padStart(2, "0");
export const daysIn = (month: string) => new Date(Number(month.slice(0, 4)), Number(month.slice(5, 7)), 0).getDate();
export const lastOf = (month: string) => `${month}-${pad(daysIn(month))}`;
export const nextDayOf = (iso: string, by = 1) => {
  const d = new Date(`${iso}T12:00:00`);
  d.setDate(d.getDate() + by);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
};

/** The days a page adds up or lists: one month, the last so many months, the running year, or from one day to another. */
export interface Range { kind: "month" | "3" | "6" | "12" | "24" | "year" | "own"; from: string; to: string }
export const firstDay = () => `${history()[0]}-01`;
/** As far back as somebody may date what they enter. */
export const longAgo = () => [firstDay(), `${Number(today().slice(0, 4)) - 10}-01-01`].sort()[0];
export const monthRange = (month: string): Range => ({ kind: "month", from: `${month}-01`, to: lastOf(month) });
export const lastMonths = (kind: "3" | "6" | "12" | "24"): Range => ({ kind, from: `${history().slice(-Number(kind))[0]}-01`, to: lastOf(thisMonth()) });
export const thisYear = (): Range => ({ kind: "year", from: `${thisMonth().slice(0, 4)}-01-01`, to: `${thisMonth().slice(0, 4)}-12-31` });
/** Exactly one calendar month is that month, however it was chosen. */
export const ownRange = (from: string, to: string): Range => (from.endsWith("-01") && (to === lastOf(from.slice(0, 7)) || (to === today() && from.slice(0, 7) === thisMonth())) ? monthRange(from.slice(0, 7)) : { kind: "own", from, to });
export const monthOf = (r: Range) => (r.kind === "month" ? r.from.slice(0, 7) : null);
export const monthsOf = (r: Range) => history().filter((m) => m >= r.from.slice(0, 7) && m <= r.to.slice(0, 7));
/** The part of a month that lies within the range. */
export const within = (r: Range, month: string): Range => ownRange(r.from > `${month}-01` ? r.from : `${month}-01`, r.to < lastOf(month) ? r.to : lastOf(month));
export const running = (r: Range) => monthOf(r) === thisMonth();
/** Up to two months read best day by day, longer ones month by month. */
export const isLong = (r: Range) => daysBetween(r.from, r.to) > 61;
export const daysOfRange = (r: Range) => Array.from({ length: daysBetween(r.from, r.to) + 1 }, (_, i) => nextDayOf(r.from, i));
export const monthCount = (r: Range) => (daysBetween(r.from, r.to < today() ? r.to : today()) + 1) / 30.44;
/** The stretch of the same length just before, or null where nothing was recorded yet. */
export function before(r: Range): Range | null {
  const months = monthsOf(r);
  if (r.kind !== "own") {
    const at = history().indexOf(months[0]) - months.length;
    return at < 0 ? null : { kind: "own", from: `${history()[at]}-01`, to: lastOf(history()[at + months.length - 1]) };
  }
  const from = nextDayOf(r.from, -(daysBetween(r.from, r.to) + 1));
  return from < firstDay() ? null : { kind: "own", from, to: nextDayOf(r.from, -1) };
}

const year = (iso: string) => (iso.slice(0, 4) === thisMonth().slice(0, 4) ? "" : iso.slice(2, 4));
export const spell = (from: string, to: string) => (from === to ? `${tinyDay(from)}${year(from)}` : `${tinyDay(from)}${year(from)} bis ${tinyDay(to)}${year(to)}`);
export const NAMES = { "3": "3 Monate", "6": "6 Monate", "12": "1 Jahr", "24": "2 Jahre", year: "Dieses Jahr" };
/** As it follows a verb: "Ausgegeben im Dezember". */
export function when(r: Range) {
  if (r.kind === "own") return r.from === r.to ? `am ${spell(r.from, r.to)}` : `vom ${spell(r.from, r.to)}`;
  return r.kind === "month" ? `im ${monthName(r.from.slice(0, 7))}` : { "3": "in 3 Monaten", "6": "in 6 Monaten", "12": "in einem Jahr", "24": "in 2 Jahren", year: "in diesem Jahr" }[r.kind];
}
export const nameOf = (r: Range) => (r.kind === "own" ? spell(r.from, r.to) : r.kind === "month" ? monthName(r.from.slice(0, 7)) : NAMES[r.kind]);

export type Span = "all" | "month" | "3" | "6" | "year" | "one" | "own";
/** What the list of bookings can be cut to. */
export const SPANS: [Span, string][] = [["all", "Alle"], ["month", "Dieser Monat"], ["3", "Letzte 3 Monate"], ["6", "Letzte 6 Monate"], ["year", "Dieses Jahr"], ["one", "Ein Monat"], ["own", "Eigener Zeitraum"]];

/** The days the widget adds up. Week, month and year always mean the running one. */
export interface Period { kind: "week" | "month" | "year" | "own"; from: string; to: string }
export const PERIODS: [Period["kind"], string][] = [["week", "Diese Woche"], ["month", "Dieser Monat"], ["year", "Dieses Jahr"], ["own", "Eigener Zeitraum"]];
const monday = () => nextDayOf(today(), -((new Date(`${today()}T12:00:00`).getDay() + 6) % 7));
export function daysOf(p: Period): { from: string; to: string; label: string } {
  if (p.kind === "week") return { from: monday(), to: today(), label: "diese Woche" };
  if (p.kind === "month") return { from: `${thisMonth()}-01`, to: today(), label: `im ${monthName(thisMonth())}` };
  if (p.kind === "year") return { from: `${thisMonth().slice(0, 4)}-01-01`, to: today(), label: "dieses Jahr" };
  return { from: p.from, to: p.to, label: p.from === p.to ? `am ${spell(p.from, p.to)}` : spell(p.from, p.to) };
}
