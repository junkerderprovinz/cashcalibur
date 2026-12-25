import { finished } from "./calendar.ts";
import type { Booking, Feed, Goal } from "./data.ts";
import { state } from "./state.ts";
import { kindOf, routeOf } from "./store.ts";

/** Money that goes aside every month in the same amount, and the account it ends up on. */
export interface Standing { key: string; name: string; way?: string; amount: number; lands: string; b: Booking }
const keyOf = (b: Booking) => `${b.name}|${b.route?.join(">") ?? b.account}`;
const OFTEN = 3;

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
