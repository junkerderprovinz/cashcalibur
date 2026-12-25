import { count } from "./format.ts";
import { active, typeOf } from "./store.ts";

/** An account as the file calls it, and the one here that it belongs to. The name is empty where the file has none. */
export interface Arriving { name: string; account: string | null }

/** The accounts that can take bookings from a file. Coins have none. */
export const takers = () => active().filter((a) => typeOf(a) !== "krypto");

/** What the lists of a look do not show: where bookings without an account go and which lines stay behind. */
export function hints({ accounts, undated }: { accounts: Arriving[]; undated: number }, here: { id: string; name: string }[], mayAdd: boolean): string {
  const said = [];
  const nameless = accounts.find((a) => !a.name);
  if (nameless) {
    const known = here.find((a) => a.id === nameless.account);
    said.push("In der Datei steht kein Kontoname.", known ? `Die Buchungen kommen zu „${known.name}“.` : mayAdd ? "Für die Buchungen entsteht ein neues Konto." : "Wähl bei „Konto“ aus, wohin die Buchungen sollen.");
  }
  if (undated) said.push(undated === 1 ? "Eine Zeile bleibt weg, weil ich ihr Datum nicht lesen kann." : `${undated} Zeilen bleiben weg, weil ich ihr Datum nicht lesen kann.`);
  return said.join(" ");
}

/** An account can arrive with nothing but the balance it began with. */
export function arrived(bookings: number, accounts: Arriving[], app: string): string {
  const n = bookings || accounts.filter((a) => !a.account).length;
  if (!n) return "Es war schon alles da.";
  const what = bookings ? count(n) : n === 1 ? "1 Konto" : `${n} Konten`;
  return `${what} aus ${app} ${n === 1 ? "ist" : "sind"} jetzt hier.`;
}
