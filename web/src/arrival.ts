import { count } from "./format.ts";
import { heldBy } from "./persons.ts";
import { state } from "./state.ts";
import { active, isMine } from "./store.ts";
import { named } from "./whose.ts";

/** An account as the file calls it, and the one here that it belongs to. The name is empty where the file has none. */
export interface Arriving { name: string; account: string | null; count: number }

/** Where the bookings of an account in the file go. */
export function goal({ account }: Pick<Arriving, "account">): string {
  const here = state.accounts.find((a) => a.id === account);
  if (!here) return "neu";
  const holder = heldBy(here);
  return `zu ${here.name}${holder ? `, ${holder[0].toLowerCase()}${holder.slice(1)}` : ""}`;
}

/** The accounts that can take bookings from a file, my own first. Coins have none. */
export const takers = () => active().filter((a) => a.kind !== "krypto").sort((a, b) => Number(isMine(b)) - Number(isMine(a)));

/** Where a statement goes: into the account that was picked or has this name, or else into a new one. Only a pick leads to one of somebody else. */
export function destination(name: string, picked?: string): { account: string } | { name: string } {
  const account = picked ?? named(name)?.id;
  return account ? { account } : { name };
}

/** What the lists of a look do not show: where bookings without an account go and which lines stay behind. */
export function hints({ accounts, undated, trades }: { accounts: Arriving[]; undated: number; trades: number }, here: { id: string; name: string }[]): string {
  const said = [];
  const nameless = accounts.find((a) => !a.name);
  if (nameless) {
    const known = here.find((a) => a.id === nameless.account);
    said.push("In der Datei steht kein Kontoname.", known ? `Die Buchungen kommen zu „${known.name}“.` : "Für die Buchungen entsteht ein neues Konto.");
  }
  if (undated) said.push(undated === 1 ? "Eine Zeile bleibt weg, weil ich ihr Datum nicht lesen kann." : `${undated} Zeilen bleiben weg, weil ich ihr Datum nicht lesen kann.`);
  if (trades) said.push(trades === 1 ? "Eine Depotbuchung bleibt weg, weil ich nur Geldkonten übernehme." : `${trades.toLocaleString("de-DE")} Depotbuchungen bleiben weg, weil ich nur Geldkonten übernehme.`);
  return said.join(" ");
}

/** An account can arrive with nothing but the balance it began with. */
export function arrived(bookings: number, accounts: Arriving[], app: string): string {
  const n = bookings || accounts.filter((a) => !a.account).length;
  if (!n) return "Es war schon alles da.";
  const what = bookings ? count(n) : n === 1 ? "1 Konto" : `${n} Konten`;
  return `${what} aus ${app} ${n === 1 ? "ist" : "sind"} jetzt hier.`;
}
