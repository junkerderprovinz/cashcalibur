import { today } from "./calendar.ts";
import { INCOME, type Booking } from "./data.ts";
import { daysBetween, money, relativeDay, shortDay } from "./format.ts";
import { named, plural, t } from "./i18n.ts";
import type { Place } from "./state.ts";
import { nameOfBooking } from "./store.ts";

/** What stands for the category while something is entered. Money that comes in belongs to the income even without a finer choice. */
export function categoryWord(place: Place | null, out: boolean) {
  const name = place?.sub ?? place?.category ?? (out ? undefined : INCOME);
  return name && named(name);
}
export const dayWord = (day: string) => (Math.abs(daysBetween(today(), day)) < 2 ? relativeDay(day, today()) : shortDay(day));
/** The commands that change a booking to what was typed. */
export const editing = (b: Booking, typed: { name: string; amount: number; day: string; account: string }, place: Place | null) => [
  { do: "editBooking", id: b.id, ...typed },
  ...(place && (place.category !== b.category || place.sub !== b.sub) ? [{ do: "sort", id: b.id, place, always: false }] : []),
];
/** All parts of a divided booking go together. */
export const dropAsk = (b: Booking) => (b.split ? t("Delete all parts?") : t("Really delete?"));
export const dropSaid = (b: Booking) => (b.split ? t("{name} has been deleted with all its parts, {sum} in total.", { name: nameOfBooking(b), sum: money(Math.abs(b.split.sum)) }) : t("{name} has been deleted.", { name: nameOfBooking(b) }));
/** What to say after sorting several bookings. Refunds stay with their purchase and are not among the sorted ones. */
export function sortedSaid(sorted: number, all: number, place: Place) {
  const said = plural(sorted, "1 transaction is now in {place}.", "{n} transactions are now in {place}.", { place: named(place.sub ?? place.category) });
  const back = all - sorted;
  return back ? `${said} ${plural(back, "One refund stays with its purchase.", "{n} refunds stay with their purchases.")}` : said;
}
