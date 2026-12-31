import { ago } from "./bank-times.ts";
import type { Account } from "./data.ts";
import { joined, money } from "./format.ts";
import { t } from "./i18n.ts";
import { state } from "./state.ts";
import { worthOf } from "./store.ts";

const signsOf = (list: Account[]) => [...new Set(list.flatMap((a) => (a.coins ?? []).map(([sign]) => sign)))];
const named = (signs: string[]) => (signs.length > 2 ? t("{n} coins", { n: signs.length }) : joined(signs));
const isPriced = (sign: string) => sign in state.coins;

/** What an account is worth, as long as that is known. */
export const worthText = (a: Account, format = money) => (!worthOf(a) && !signsOf([a]).every(isPriced) ? t("unknown") : format(worthOf(a)));

/** The server asks for prices every half hour, so after this long something is wrong. */
const OLD = 6 * 3_600_000;
/** Why the coins of these accounts are worth something else than the sum says. */
export function doubts(list: Account[], now = Date.now()): string[] {
  const signs = signsOf(list);
  const without = signs.filter((s) => !isPriced(s));
  const priced = signs.filter(isPriced);
  const old = priced.filter((s) => now - Date.parse(state.coins[s].at) > OLD);
  const lines: string[] = [];
  if (without.length) lines.push(list.some(worthOf) ? t("Without {coins}, the price is missing", { coins: named(without) }) : t("The price for {coins} is missing", { coins: named(without) }));
  if (old.length) {
    const values = { coins: named(old), when: ago(old.map((s) => state.coins[s].at).sort()[0], now) };
    lines.push(old.length < priced.length ? t("Prices of {coins} last updated {when}", values) : t("Prices last updated {when}", values));
  }
  return lines;
}
