import { state } from "./state.ts";
import type { Account } from "./data.ts";
import { active, typeOf } from "./store.ts";

/** Cash lies at no bank. */
const CASH = /^(bar|kasse)$|bargeld|portemonnaie|geldbörse|geldbeutel|brieftasche/i;
/** The accounts a bank could turn out to have as well. */
export const byHand = () => active().filter((a) => !a.connected && !CASH.test(a.name.trim()));
const isMoney = (a: Account) => ["giro", "sparen"].includes(typeOf(a));
/** What the user keeps by hand that one of a bank could be. One that nobody said the kind of passes for cash and could be any. */
export const candidates = (of: Account) => byHand().filter((a) => typeOf(a) === "bar" || typeOf(a) === typeOf(of) || (isMoney(a) && isMoney(of)));
/** Accounts are numbered in the order they come, so everything new lies above this. */
export const newest = () => Math.max(0, ...state.accounts.map((a) => Number(a.id)));
/** What banks have brought since then that could be here already. */
export const brought = (since: number) => state.accounts.filter((a) => a.connected && Number(a.id) > since && candidates(a).length > 0);
