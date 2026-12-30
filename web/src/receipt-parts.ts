import type { Booking } from "./data.ts";
import { money } from "./format.ts";
import { t } from "./i18n.ts";
import type { Place } from "./state.ts";

/** What the assistant read on a receipt, with its sums in cents. `complete` means that the items add up to the total. */
export interface Reading { total: number; day: string | null; shop: string | null; place: Place | null; items: Item[]; complete: boolean }
export interface Item { name: string; amount: number; place: Place | null }

type Paid = Pick<Booking, "amount" | "category">;
const fits = (reading: Reading, b: Paid) => reading.total === Math.round(-b.amount * 100);
const elsewhere = (reading: Reading, b: Paid, known: string[]) => reading.items.filter((i): i is Item & { place: Place } => !!i.place && i.place.category !== b.category && known.includes(i.place.category));
/** The items that belong to another category than the booking they were paid with. Nothing where the receipt was read in part or shows another sum, since a split has to add up. */
export function othersOn(reading: Reading, b: Paid, known: string[]) {
  if (!reading.complete || !fits(reading, b)) return [];
  const others = elsewhere(reading, b, known);
  return others.reduce((s, i) => s + i.amount, 0) < reading.total ? others : [];
}
/** Why a receipt offers nothing to split. */
export function whyWhole(reading: Reading, b: Paid, known: string[]) {
  if (!reading.complete) return t("Your AI could not read everything on the receipt.");
  if (!fits(reading, b)) return t("The receipt says {total}, the transaction {amount}. That is why I can't split it.", { total: money(reading.total / 100), amount: money(-b.amount) });
  return elsewhere(reading, b, known).length ? t("Everything on the receipt belongs to another category.") : t("Nothing on the receipt belongs anywhere else.");
}
/** One part for each place, in euros. A discount lowers the place it belongs to. */
export function partsOf(items: (Item & { place: Place })[]) {
  const groups = Map.groupBy(items, (i) => `${i.place.category}|${i.place.sub ?? ""}`);
  return [...groups.values()].map((list) => ({ ...list[0].place, amount: list.reduce((s, i) => s + i.amount, 0) / 100 })).filter((p) => p.amount > 0);
}
