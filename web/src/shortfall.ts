import { euros, shortDay } from "./format.ts";
import { free, payday } from "./store.ts";

/** Whether a sum means that money is missing. Less than half a cent is none. */
export const isShort = (sum: number) => Math.round(sum * 100) < 0;
/** Without a known salary the money has to last until the end of the month. */
export const paid = () => payday().amount > 0;
const ends = () => (paid() ? "Zahltag" : "Monatsende");

/** What stands above the free amount. A shortfall is shown as the positive sum that is missing. */
export const freeLabel = () => (isShort(free().left) ? `Bis zum ${shortDay(payday().day)} fehlen dir` : `Das kannst du bis ${shortDay(payday().day)} noch ausgeben`);
export const freeLine = () => `${paid() ? "Dann kommt dein Gehalt" : "Dann ist der Monat um"}.${isShort(free().left) ? "" : ` Bis dahin sind es ${euros(free().perDay)} am Tag.`}`;
/** The same for what is left on a day ahead, or on the last one where none is given. */
export function leftLabel(left: number, day?: string) {
  const when = `Am ${day ? shortDay(day) : ends()}`;
  if (isShort(left)) return `${when} fehlen dir etwa`;
  return day ? `${when} hast du noch etwa` : `${when} sind noch etwa da`;
}
/** How it ends if spending goes on like this. */
export function outlook() {
  const left = Math.round(free().atPayday);
  return isShort(left) ? `fehlen dir am ${ends()} etwa ${euros(-left)}` : `sind am ${ends()} noch etwa ${euros(left)} da`;
}
