import type { Booking } from "./data.ts";
import { count, money } from "./format.ts";
import type { Place } from "./state.ts";
import { nameOfBooking } from "./store.ts";

/** All parts of a divided booking go together. */
export const dropAsk = (b: Booking) => (b.split ? "Alle Teile löschen?" : "Wirklich löschen?");
export const dropSaid = (b: Booking) => (b.split ? `${nameOfBooking(b)} ist mit allen Teilen gelöscht, zusammen ${money(Math.abs(b.split.sum))}.` : `${nameOfBooking(b)} ist gelöscht.`);
/** What to say after sorting several bookings. Refunds stay with their purchase and are not among the sorted ones. */
export function sortedSaid(sorted: number, all: number, place: Place) {
  const said = `${count(sorted)} ${sorted === 1 ? "zählt" : "zählen"} jetzt zu ${place.sub ?? place.category}.`;
  const back = all - sorted;
  return back ? `${said} ${back === 1 ? "Eine Erstattung bleibt bei ihrem Einkauf" : `${back} Erstattungen bleiben bei ihrem Einkauf`}.` : said;
}
