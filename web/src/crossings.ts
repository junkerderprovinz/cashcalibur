import type { Booking, Crossing } from "./data.ts";
import { others } from "./persons.ts";
import { state } from "./state.ts";
import { sayDone, tell } from "./store.ts";

const accountOf = (id: string) => state.accounts.find((a) => a.id === id);
const called = (id: string) => accountOf(id)?.name ?? "";

/** The pairs of accounts the app still asks about. */
export const unclear = () => state.crossings.filter((c) => c.moves === null);
export const crossingOf = (b: Booking) => state.crossings.find((c) => c.bookings.includes(b.id));
export const between = (c: Crossing) => `Von ${called(c.account)} an ${called(c.other)}`;
export function question(c: Crossing) {
  const holder = others().find((p) => p.id === accountOf(c.other)?.holder)?.name;
  return `Ist das eine Ausgabe, etwa für die Miete, oder nur eine Umbuchung?${holder ? ` ${called(c.other)} ist von ${holder}.` : ""}`;
}
export const transferTo = (c: Crossing) => `Umbuchung an ${called(c.other)}`;

/** Counts for every payment between the two accounts, those that are still to come as well. */
export async function settleCrossing({ account, other }: Crossing, moves: boolean) {
  if (await tell({ do: "crossing", account, other, moves })) sayDone(`Zahlungen an ${called(other)} ${moves ? "sind Umbuchungen" : "zählen als Ausgaben"}, auch die bisherigen.`);
}
