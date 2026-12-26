import { finished, today } from "./calendar.ts";
import type { Account, Booking, Feed, Goal } from "./data.ts";
import { daysBetween } from "./format.ts";
import { state } from "./state.ts";
import { active, isDepot, isMine, kindOf, routeOf } from "./store.ts";

/** Money that goes aside every month in the same amount, and the account it ends up on. */
export interface Standing { key: string; name: string; way?: string; amount: number; lands: string; b: Booking }
const keyOf = (b: Booking) => `${b.name}|${b.route?.join(">") ?? b.account}`;
const OFTEN = 3;
/** A month, and some days for a debit that comes late. */
const OVERDUE = 41;

export function standing(): Standing[] {
  const groups = new Map<string, Booking[]>();
  // A goal cannot lie on an account one does not see.
  const goesAside = (b: Booking) => (b.route ? b.route[1] !== null : kindOf(b.category) === "save");
  for (const b of state.bookings) if (b.amount < 0 && goesAside(b)) groups.set(keyOf(b), [...(groups.get(keyOf(b)) ?? []), b]);
  return [...groups].flatMap(([key, list]) => {
    const b = list[0];
    const alike = finished().filter((m) => list.some((x) => x.day.startsWith(m) && x.amount === b.amount));
    return alike.length < OFTEN ? [] : [{ key, name: b.name, way: routeOf(b), amount: -b.amount, lands: b.route?.[1] ?? b.account, b }];
  });
}
export const standingOf = (b: Booking) => standing().find((s) => s.key === keyOf(b));
const shares = (key: string, but?: string) => state.goals.filter((g) => g.id !== but).flatMap((g) => g.feeds ?? []).filter((f) => f.key === key);
/** What of a recurring booking is not meant for another goal yet. */
export const spareOf = (s: Standing, but?: string) => Math.round((s.amount - shares(s.key, but).reduce((sum, f) => sum + f.amount, 0)) * 100) / 100;
export const fedBy = (key: string) => state.goals.filter((g) => g.feeds?.some((f) => f.key === key));
export const withFeeds = (feeds: Feed[]): Partial<Goal> => ({ feeds: feeds.length ? feeds : undefined, monthly: feeds.reduce((s, f) => s + f.amount, 0) });

/** Whether the user can still say which account their part of a common goal lies on, since nothing is tied to one yet. */
export const isLoose = (g: Goal) => !!g.joint && (g.account === null || (!g.saved && !g.feeds?.length));
/** Whether a recurring booking can add to a goal. In a common one it counts for whoever it takes the money from. */
export const canFeed = (s: Standing, g: Goal) => (g.account === s.lands || isLoose(g)) && (!g.joint || state.accounts.some((a) => a.id === s.b.account && isMine(a)));

/** The account the money of a feed ends up on. */
const landsOn = (key: string) => key.split(/[|>]/).at(-1);
/** Whether the feeds of a goal still fit when it lies on this account. */
export const keepsFeeds = (g: Goal, account: string | null) => !!g.feeds?.length && (g.account === account || g.feeds.every((f) => landsOn(f.key) === account));
export const lastFor = (key: string) => state.bookings.find((b) => b.amount < 0 && keyOf(b) === key);
export function stillComes(key: string) {
  const last = lastFor(key);
  return !!last && daysBetween(last.day, today()) <= OVERDUE;
}
/** What a goal gets every month, without the bookings that have stopped coming. */
export const arriving = (g: Goal) => Math.round((g.monthly - (g.feeds ?? []).filter((f) => !stillComes(f.key)).reduce((s, f) => s + f.amount, 0)) * 100) / 100;

/** The accounts a goal can lie on, together with the one it is on by now. */
export function holders(now?: string | null): Account[] {
  const list = active().filter((a) => !a.coins && !isDepot(a));
  const own = state.accounts.find((a) => a.id === now);
  return own && !list.includes(own) ? [own, ...list] : list;
}
