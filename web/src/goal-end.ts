import { thisMonth } from "./calendar.ts";
import type { Goal } from "./data.ts";
import { farMonth } from "./format.ts";
import { t } from "./i18n.ts";
import { monthAfter } from "./rhythm.ts";
import { arriving } from "./standing.ts";
import { state } from "./state.ts";

const cents = (n: number) => Math.round(n * 100) / 100;
/** Everything that is in a goal, whoever has put it there. */
export const inside = (g: Goal) => (g.joint ? cents(g.joint.people.reduce((s, p) => s + p.saved, 0)) : g.saved);
/** What a goal comes to for the user: all of it that the others have not saved yet. */
export const ownTarget = (g: Goal) => Math.max(g.saved, cents(g.target - inside(g) + g.saved));
/** What lies on an account and is not meant for a goal yet. */
export function unplanned(account: string) {
  const a = state.accounts.find((a) => a.id === account);
  return cents((a?.balance ?? 0) - (a?.meant ?? 0) - state.goals.filter((g) => g.account === account).reduce((s, g) => s + g.saved, 0));
}
/** Those who save for a goal beside the user. */
export const savers = (g: Goal) => (g.joint?.people ?? []).map((p) => p.person).filter((id) => id !== state.person.id);
/** Whether the user decides what the goal is and who is in it. */
export const isOwner = (g: Goal) => !g.joint || g.joint.owner === state.person.id;

const CENTURY = 1200;
/** The month a goal is reached in, unless that is more than a hundred years away. */
export function goalEnd(g: Pick<Goal, "target" | "saved" | "monthly">) {
  const months = Math.ceil((g.target - g.saved) / g.monthly);
  return g.monthly > 0 && months <= CENTURY ? monthAfter(thisMonth(), months) : null;
}
export const done = (g: Goal) => inside(g) >= g.target;
/** Tells a single time that something has been reached which was still open at the start. */
export function onceReached(reached: () => boolean) {
  let waiting = !reached();
  return () => { const now = waiting && reached(); if (now) waiting = false; return now; };
}
const COUNT = [t("Two of you"), t("Three of you"), t("Four of you"), t("Five of you"), t("Six of you")];
const together = (n: number) => COUNT[n - 2] ?? t("{n} of you", { n });
export function goalLine(g: Goal) {
  if (g.joint) return `${together(g.joint.people.length)}, ${done(g) ? t("reached") : g.joint.end ? t("done in {month}", { month: farMonth(g.joint.end) }) : t("still open")}`;
  const monthly = arriving(g);
  const end = goalEnd({ ...g, monthly });
  return done(g) ? t("reached") : end ? t("done in {month}", { month: farMonth(end) }) : monthly > 0 ? t("done in over 100 years") : g.monthly > 0 ? t("nothing is being added at the moment") : t("no fixed amount a month");
}
