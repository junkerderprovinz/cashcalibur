import type { Booking } from "./data.ts";
import type { Place } from "./state.ts";

/** What the assistant read on a receipt, with its sums in cents. `complete` means that the items add up to the total. */
export interface Reading { total: number; day: string | null; shop: string | null; place: Place | null; items: Item[]; complete: boolean }
export interface Item { name: string; amount: number; place: Place | null }

/** The items that belong to another category than the booking they were paid with. Nothing where the receipt was read in part or shows another sum, since a split has to add up. */
export function othersOn(reading: Reading, b: Pick<Booking, "amount" | "category">, known: string[]) {
  if (!reading.complete || reading.total !== Math.round(-b.amount * 100)) return [];
  const others = reading.items.filter((i): i is Item & { place: Place } => !!i.place && i.place.category !== b.category && known.includes(i.place.category));
  return others.reduce((s, i) => s + i.amount, 0) < reading.total ? others : [];
}
/** One part for each place, in euros. A discount lowers the place it belongs to. */
export function partsOf(items: (Item & { place: Place })[]) {
  const groups = Map.groupBy(items, (i) => `${i.place.category}|${i.place.sub ?? ""}`);
  return [...groups.values()].map((list) => ({ ...list[0].place, amount: list.reduce((s, i) => s + i.amount, 0) / 100 })).filter((p) => p.amount > 0);
}
