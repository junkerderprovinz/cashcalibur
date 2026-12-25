import { state } from "./state.ts";
import type { Account, AccountKind } from "./data.ts";
import { active } from "./store.ts";

/** Cash lies at no bank. */
const CASH = /^(bar|kasse)$|bargeld|portemonnaie|geldbörse|geldbeutel|brieftasche/i;
/** The accounts a bank could turn out to have as well. */
export const byHand = () => active().filter((a) => !a.connected && !CASH.test(a.name.trim()));
const SAVED = /spar|tagesgeld|festgeld|rücklage|notgroschen/;
/** What an account is by its name. A Sparkasse or a Sparda-Bank does not make it savings. */
export function guessKind(name: string): AccountKind {
  const bare = name.toLowerCase().replace(/sparkasse|sparda/g, "");
  return SAVED.test(bare) ? "sparen" : bare.includes("giro") ? "giro" : "bar";
}
const isMoney = (a: Account) => ["giro", "sparen"].includes(a.kind);
/** What the user keeps by hand that one of a bank could be. One that nobody said the kind of passes for cash and could be any. */
export const candidates = (of: Account) => byHand().filter((a) => a.kind === "bar" || a.kind === of.kind || (isMoney(a) && isMoney(of)));
/** What is left of that for an account the user is asked about. One by hand can only be one of the bank, and the first pick counts. */
export function left(of: Account, asked: Account[], picks: Record<string, string | undefined>) {
  const taken = asked.slice(0, asked.indexOf(of)).map((a) => picks[a.id]);
  return candidates(of).filter((a) => !taken.includes(a.id));
}
/** Lets the account of a bank go on as one kept by hand. The widget is the only place outside of the accounts that may show it. */
export function joining(a: Account, own: Account) {
  const { widget } = state;
  return [{ do: "joinAccount", id: a.id, with: own.id }, ...(widget.shows === a.id ? [{ do: "prefs", patch: { widget: { ...widget, shows: own.id } } }] : [])];
}
/** Accounts are numbered in the order they come, so everything new lies above this. */
export const newest = () => Math.max(0, ...state.accounts.map((a) => Number(a.id)));
/** What banks have brought since then that could be here already. */
export const brought = (since: number) => state.accounts.filter((a) => a.connected && Number(a.id) > since && candidates(a).length > 0);
