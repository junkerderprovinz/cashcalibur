import { thisMonth, today } from "./calendar.ts";
import type { Contract, Rhythm } from "./data.ts";
import { daysBetween } from "./format.ts";
import { t } from "./i18n.ts";
import { daysIn, nextDayOf } from "./periods.ts";
import { state } from "./state.ts";

export const RHYTHMS: [Rhythm, string, string][] = [
  [1, t("Every month"), t("a month")], [2, t("Every 2 months"), t("every 2 months")], [3, t("Every quarter"), t("a quarter")], [6, t("Every 6 months"), t("every 6 months")], [12, t("Every year"), t("a year")], [24, t("Every 2 years"), t("every 2 years")],
];
/** Any other number of months reads like those to pick from. */
export function rhythmFor(every: number): [Rhythm, string, string] {
  const said = every % 12 ? t("every {n} months", { n: every }) : t("every {n} years", { n: every / 12 });
  return RHYTHMS.find(([n]) => n === every) ?? [every, said[0].toUpperCase() + said.slice(1), said];
}
export const rhythmOf = (c: Contract) => rhythmFor(c.every ?? 1);
/** The rhythm that fits the distance between the last debits, newest first, once there are two. Those less than half a month apart belong together. */
export function foundRhythm(days: string[]) {
  const before = days.find((d) => daysBetween(d, days[0]) > 15);
  return before && RHYTHMS.find(([n]) => n === Math.round(daysBetween(before, days[0]) / 30.44));
}
const pad = (n: number) => String(n).padStart(2, "0");
export const monthAfter = (month: string, by = 1) => {
  const n = Number(month.slice(0, 4)) * 12 + Number(month.slice(5, 7)) - 1 + by;
  return `${Math.floor(n / 12)}-${pad((n % 12) + 1)}`;
};
/** The day of a debit in this month. The 31st falls on the last day of a shorter one. */
export const dayIn = (month: string, day: number) => `${month}-${pad(Math.min(day, daysIn(month)))}`;
/** Whether a contract has taken its last debit. */
export const over = (c: Contract) => (c.until ? c.until < thisMonth() : !c.next);
/** The day a loan is paid on shows with its first debit. */
export const dayOpen = (c: Contract) => !c.account && state.loans.some((l) => l.name === c.name);
/** A debit that has not come by today is expected tomorrow. Nothing once a contract has taken its last one. */
export const nextDebit = (c: Contract) => c.next && (c.next > today() ? c.next : nextDayOf(today()));
