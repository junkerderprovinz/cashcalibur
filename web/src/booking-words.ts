import { today } from "./calendar.ts";
import { INCOME, type Booking } from "./data.ts";
import { count, daysBetween, money, relativeDay, shortDay } from "./format.ts";
import type { Place } from "./state.ts";
import { nameOfBooking } from "./store.ts";

/** What stands for the category while something is entered. Money that comes in belongs to the income even without a finer choice. */
export const categoryWord = (place: Place | null, out: boolean) => place?.sub ?? place?.category ?? (out ? undefined : INCOME);
export const dayWord = (day: string) => (Math.abs(daysBetween(today(), day)) < 2 ? relativeDay(day, today()) : shortDay(day));
/** The commands that change a booking to what was typed. */
export const editing = (b: Booking, typed: { name: string; amount: number; day: string; account: string }, place: Place | null) => [
  { do: "editBooking", id: b.id, ...typed },
  ...(place && (place.category !== b.category || place.sub !== b.sub) ? [{ do: "sort", id: b.id, place, always: false }] : []),
];
/** All parts of a divided booking go together. */
export const dropAsk = (b: Booking) => (b.split ? "Alle Teile löschen?" : "Wirklich löschen?");
export const dropSaid = (b: Booking) => (b.split ? `${nameOfBooking(b)} ist mit allen Teilen gelöscht, zusammen ${money(Math.abs(b.split.sum))}.` : `${nameOfBooking(b)} ist gelöscht.`);
/** What to say after sorting several bookings. Refunds stay with their purchase and are not among the sorted ones. */
export function sortedSaid(sorted: number, all: number, place: Place) {
  const said = `${count(sorted)} ${sorted === 1 ? "zählt" : "zählen"} jetzt zu ${place.sub ?? place.category}.`;
  const back = all - sorted;
  return back ? `${said} ${back === 1 ? "Eine Erstattung bleibt bei ihrem Einkauf" : `${back} Erstattungen bleiben bei ihrem Einkauf`}.` : said;
}
