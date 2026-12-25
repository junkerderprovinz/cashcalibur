import { thisMonth, today } from "./calendar.ts";
import { isDue, type Contract, type Rhythm } from "./data.ts";
import { daysIn } from "./periods.ts";

export const RHYTHMS: [Rhythm, string, string][] = [
  [1, "Jeden Monat", "im Monat"], [2, "Alle 2 Monate", "alle 2 Monate"], [3, "Vierteljährlich", "im Vierteljahr"], [6, "Halbjährlich", "im halben Jahr"], [12, "Jährlich", "im Jahr"], [24, "Alle 2 Jahre", "alle 2 Jahre"],
];
export const rhythmOf = (c: Contract) => RHYTHMS.find(([n]) => n === (c.every ?? 1))!;
/** The rhythm that fits the distance between the last debits, once there are two. */
export function foundRhythm(days: string[]) {
  const months = [...new Set(days.map((d) => Number(d.slice(0, 4)) * 12 + Number(d.slice(5, 7))))].sort((a, b) => b - a);
  return months.length > 1 ? RHYTHMS.find(([n]) => n === months[0] - months[1]) : undefined;
}
const pad = (n: number) => String(n).padStart(2, "0");
export const monthAfter = (month: string, by = 1) => {
  const n = Number(month.slice(0, 4)) * 12 + Number(month.slice(5, 7)) - 1 + by;
  return `${Math.floor(n / 12)}-${pad((n % 12) + 1)}`;
};
/** The day of a debit in this month. The 31st falls on the last day of a shorter one. */
export const dayIn = (month: string, day: number) => `${month}-${pad(Math.min(day, daysIn(month)))}`;
/** Whether a contract has taken its last debit. */
export const over = (c: Contract) => !!c.until && c.until < thisMonth();
/** Nothing once a contract has taken its last one. */
export function nextDebit(c: Contract) {
  for (let m = thisMonth(); !c.until || m <= c.until; m = monthAfter(m)) if (isDue(c, m) && dayIn(m, c.day) > today()) return dayIn(m, c.day);
}
