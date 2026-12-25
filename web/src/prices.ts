import { ago } from "./bank-times.ts";
import type { Account } from "./data.ts";
import { money } from "./format.ts";
import { state } from "./state.ts";
import { worthOf } from "./store.ts";

const signsOf = (list: Account[]) => [...new Set(list.flatMap((a) => (a.coins ?? []).map(([sign]) => sign)))];
const named = (signs: string[]) => (signs.length > 2 ? `${signs.length} Coins` : signs.join(" und "));
const isPriced = (sign: string) => sign in state.coins;

/** What an account is worth, as long as that is known. */
export const worthText = (a: Account, format = money) => (!worthOf(a) && !signsOf([a]).every(isPriced) ? "unbekannt" : format(worthOf(a)));

/** The server asks for prices every half hour, so after this long something is wrong. */
const OLD = 6 * 3_600_000;
/** Why the coins of these accounts are worth something else than the sum says. */
export function doubts(list: Account[], now = Date.now()): string[] {
  const signs = signsOf(list);
  const without = signs.filter((s) => !isPriced(s));
  const priced = signs.filter(isPriced);
  const old = priced.filter((s) => now - Date.parse(state.coins[s].at) > OLD);
  const lines: string[] = [];
  if (without.length) lines.push(list.some(worthOf) ? `Ohne ${named(without)}, dafür fehlt der Kurs` : `Für ${named(without)} fehlt der Kurs`);
  if (old.length) lines.push(`Kurse${old.length < priced.length ? ` von ${named(old)}` : ""} zuletzt abgerufen ${ago(old.map((s) => state.coins[s].at).sort()[0], now)}`);
  return lines;
}
