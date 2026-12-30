import type { Booking, Crossing } from "./data.ts";
import { named, t } from "./i18n.ts";
import { others } from "./persons.ts";
import { state } from "./state.ts";
import { sayDone, tell } from "./store.ts";

const accountOf = (id: string) => state.accounts.find((a) => a.id === id);
const called = (id: string) => named(accountOf(id)?.name ?? "");

/** The pairs of accounts the app still asks about. */
export const unclear = () => state.crossings.filter((c) => c.moves === null);
export const crossingOf = (b: Booking) => state.crossings.find((c) => c.bookings.includes(b.id));
export const between = (c: Crossing) => t("From {from} to {to}", { from: called(c.account), to: called(c.other) });
export function question(c: Crossing) {
  const holder = others().find((p) => p.id === accountOf(c.other)?.holder)?.name;
  const asked = t("Is this spending, such as for the rent, or only a transfer?");
  return holder ? `${asked} ${t("{account} belongs to {person}.", { account: called(c.other), person: holder })}` : asked;
}
export const transferTo = (c: Crossing) => t("Transfer to {account}", { account: called(c.other) });

/** Counts for every payment between the two accounts, those that are still to come as well. */
export async function settleCrossing({ account, other }: Crossing, moves: boolean) {
  if (await tell({ do: "crossing", account, other, moves })) sayDone(t(moves ? "Payments to {account} are transfers, the earlier ones too." : "Payments to {account} count as spending, the earlier ones too.", { account: called(other) }));
}
