import { count, farDay } from "./format.ts";

/** What the server read in a statement before anything is taken over. */
export interface Contents { count: number; from: string | null; to: string | null; skipped: number }

/** Lets the user check the days, since some files do not say whether the day or the month comes first. */
export function contents({ count: n, from, to, skipped }: Contents) {
  const days = from === to ? `vom ${farDay(from!)}` : `vom ${farDay(from!)} bis zum ${farDay(to!)}`;
  const lost = skipped === 1 ? " Eine Zeile kann ich nicht lesen, sie fehlt dann." : skipped ? ` ${skipped} Zeilen kann ich nicht lesen, sie fehlen dann.` : "";
  return `In der Datei ${n === 1 ? "steht" : "stehen"} ${count(n)} ${days}.${lost}`;
}
