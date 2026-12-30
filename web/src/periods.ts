import { history, thisMonth, today } from "./calendar.ts";
import { daysBetween, monthName, tinyDay } from "./format.ts";
import { language, t } from "./i18n.ts";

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

const year = (iso: string) => (iso.slice(0, 4) === thisMonth().slice(0, 4) ? "" : `${language === "de" ? "" : "/"}${iso.slice(2, 4)}`);
const dated = (iso: string) => `${tinyDay(iso)}${year(iso)}`;
export const spell = (from: string, to: string) => (from === to ? dated(from) : t("{from} to {to}", { from: dated(from), to: dated(to) }));
export const NAMES = { "3": t("3 months"), "6": t("6 months"), "12": t("1 year"), "24": t("2 years"), year: t("This year") };
/** As it follows a verb: "Spent in December". */
export function when(r: Range) {
  if (r.kind === "own") return r.from === r.to ? t("on {day}", { day: spell(r.from, r.to) }) : t("from {range}", { range: spell(r.from, r.to) });
  return r.kind === "month" ? t("in {month}", { month: monthName(r.from.slice(0, 7)) }) : { "3": t("in the last 3 months"), "6": t("in the last 6 months"), "12": t("in the last year"), "24": t("in the last 2 years"), year: t("this year") }[r.kind];
}
export const nameOf = (r: Range) => (r.kind === "own" ? spell(r.from, r.to) : r.kind === "month" ? monthName(r.from.slice(0, 7)) : NAMES[r.kind]);

export type Span = "all" | "month" | "3" | "6" | "year" | "one" | "own";
/** What the list of bookings can be cut to. */
export const SPANS: [Span, string][] = [["all", t("All")], ["month", t("This month")], ["3", t("Last 3 months")], ["6", t("Last 6 months")], ["year", t("This year")], ["one", t("One month")], ["own", t("Your own period")]];

/** The days the widget adds up. Week, month and year always mean the running one. */
export interface Period { kind: "week" | "month" | "year" | "own"; from: string; to: string }
export const PERIODS: [Period["kind"], string][] = [["week", t("This week")], ["month", t("This month")], ["year", t("This year")], ["own", t("Your own period")]];
const monday = () => nextDayOf(today(), -((new Date(`${today()}T12:00:00`).getDay() + 6) % 7));
export function daysOf(p: Period): { from: string; to: string; label: string } {
  if (p.kind === "week") return { from: monday(), to: today(), label: t("this week") };
  if (p.kind === "month") return { from: `${thisMonth()}-01`, to: today(), label: t("in {month}", { month: monthName(thisMonth()) }) };
  if (p.kind === "year") return { from: `${thisMonth().slice(0, 4)}-01-01`, to: today(), label: t("this year|in the widget") };
  return { from: p.from, to: p.to, label: p.from === p.to ? t("on {day}", { day: spell(p.from, p.to) }) : spell(p.from, p.to) };
}
