import { history, today } from "./calendar.ts";
import { total, type Booking } from "./data.ts";
import { shift } from "./notice.ts";
import { state } from "./state.ts";
import { bookingOf } from "./store.ts";

/** What its category says of a booking. Money that is no spending does not go along with it. */
export function byCategory(b: Booking) {
  const category = state.categories.find((c) => c.name === b.category);
  return !b.aside && !!(category?.tax || category?.subs.find((s) => s.name === b.sub)?.tax);
}
/** Money that came back goes by its purchase. */
export function countsForTax(b: Booking) {
  const bought = bookingOf(b.refundOf ?? "") ?? b;
  return bought.tax ?? byCategory(bought);
}

/** The years there is anything of, and the one most people are at: until the summer that is the last one. */
export const taxYears = () => [...new Set(history().map((m) => m.slice(0, 4)))];
export const usualYear = () => { const year = shift(today(), "6m", -1).slice(0, 4); return taxYears().includes(year) ? year : today().slice(0, 4); };

export interface Gathered { category: string | null; sum: number; count: number; receipts: number }
/** What a year comes to in each category, in their usual order. */
export function gathered(year: string): Gathered[] {
  const list = Map.groupBy(state.bookings.filter((b) => b.day.startsWith(year) && countsForTax(b)), (b) => b.category);
  return [...state.categories.map((c) => c.name), null].flatMap((category) => {
    const found = list.get(category);
    return found ? [{ category, sum: total(found), count: found.length, receipts: found.filter((b) => b.receipt).length }] : [];
  });
}
