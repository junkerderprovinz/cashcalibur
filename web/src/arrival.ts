import { named as shown, plural, t } from "./i18n.ts";
import { others } from "./persons.ts";
import { state } from "./state.ts";
import { active, isMine } from "./store.ts";
import { named } from "./whose.ts";

/** An account as the file calls it, and the one here that it belongs to. The name is empty where the file has none. */
export interface Arriving { name: string; account: string | null; count: number }

/** Where the bookings of an account in the file go. */
export function goal({ account }: Pick<Arriving, "account">): string {
  const here = state.accounts.find((a) => a.id === account);
  if (!here) return t("new");
  const name = shown(here.name);
  const holder = others().find((p) => p.id === here.holder);
  if (!holder) return t("to {account}", { account: name });
  return holder.name ? t("to {account}, from {person}", { account: name, person: holder.name }) : t("to {account}, shared with you", { account: name });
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
    said.push(t("The file has no account name."), known ? t("The transactions go to “{name}”.", { name: shown(known.name) }) : t("A new account is created for the transactions."));
  }
  if (undated) said.push(plural(undated, "One row is left out because I can't read its date.", "{n} rows are left out because I can't read their dates."));
  if (trades) said.push(plural(trades, "One investment transaction is left out because I only import money accounts.", "{n} investment transactions are left out because I only import money accounts."));
  return said.join(" ");
}

/** An account can arrive with nothing but the balance it began with. */
export function arrived(bookings: number, accounts: Arriving[], app: string): string {
  const n = bookings || accounts.filter((a) => !a.account).length;
  if (!n) return t("Everything was already here.");
  return bookings
    ? plural(n, "1 transaction from {app} is here now.", "{n} transactions from {app} are here now.", { app })
    : plural(n, "1 account from {app} is here now.", "{n} accounts from {app} are here now.", { app });
}
