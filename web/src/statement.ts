import { farDay } from "./format.ts";
import { plural } from "./i18n.ts";

/** What the server read in a statement before anything is taken over. */
export interface Contents { count: number; from: string | null; to: string | null; skipped: number }

/** Lets the user check the days, since some files do not say whether the day or the month comes first. */
export function contents({ count: n, from, to, skipped }: Contents) {
  const days = { from: farDay(from!), to: farDay(to!) };
  const said = plural(n, "The file has 1 transaction, from {from}.", from === to ? "The file has {n} transactions, from {from}." : "The file has {n} transactions, from {from} to {to}.", days);
  return skipped ? `${said} ${plural(skipped, "I can't read one line, so it will be missing.", "I can't read {n} lines, so they will be missing.")}` : said;
}
