import { thisMonth } from "./calendar.ts";
import type { Goal } from "./data.ts";
import { farMonth } from "./format.ts";
import { monthAfter } from "./rhythm.ts";

const CENTURY = 1200;
/** The month a goal is reached in, unless that is more than a hundred years away. */
export function goalEnd(g: Pick<Goal, "target" | "saved" | "monthly">) {
  const months = Math.ceil((g.target - g.saved) / g.monthly);
  return g.monthly > 0 && months <= CENTURY ? monthAfter(thisMonth(), months) : null;
}
export const done = (g: Goal) => g.saved >= g.target;
export function goalLine(g: Goal) {
  const end = goalEnd(g);
  return done(g) ? "geschafft" : end ? `fertig im ${farMonth(end)}` : g.monthly > 0 ? "fertig in über 100 Jahren" : "ohne festen Betrag im Monat";
}
