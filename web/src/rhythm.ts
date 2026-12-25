import { thisMonth, today } from "./calendar.ts";
import type { Contract, Rhythm } from "./data.ts";
import { daysBetween } from "./format.ts";
import { daysIn, nextDayOf } from "./periods.ts";
import { state } from "./state.ts";

export const RHYTHMS: [Rhythm, string, string][] = [
  [1, "Jeden Monat", "im Monat"], [2, "Alle 2 Monate", "alle 2 Monate"], [3, "Vierteljährlich", "im Vierteljahr"], [6, "Halbjährlich", "im halben Jahr"], [12, "Jährlich", "im Jahr"], [24, "Alle 2 Jahre", "alle 2 Jahre"],
];
/** Any other number of months reads like those to pick from. */
export function rhythmFor(every: number): [Rhythm, string, string] {
  const said = every % 12 ? `alle ${every} Monate` : `alle ${every / 12} Jahre`;
  return RHYTHMS.find(([n]) => n === every) ?? [every, `A${said.slice(1)}`, said];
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
