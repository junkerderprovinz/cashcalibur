import { euros, shortDay } from "./format.ts";
import { t } from "./i18n.ts";
import { free, payday } from "./store.ts";

/** Whether a sum means that money is missing. Less than half a cent is none. */
export const isShort = (sum: number) => Math.round(sum * 100) < 0;
/** Without a known salary the money has to last until the end of the month. */
export const paid = () => payday().amount > 0;

/** What stands above the free amount. A shortfall is shown as the positive sum that is missing. */
export const freeLabel = () => t(isShort(free().left) ? "Until {day} you are short by" : "You can still spend this until {day}", { day: shortDay(payday().day) });
export const freeLine = () => `${paid() ? t("Then your salary comes in.") : t("Then the month is over.")}${isShort(free().left) ? "" : ` ${t("Until then that is {sum} a day.", { sum: euros(free().perDay) })}`}`;
/** The same for what is left on a day ahead, or on the last one where none is given. */
export function leftLabel(left: number, day?: string) {
  const short = isShort(left);
  if (day) return t(short ? "On {day} you will be short by about" : "On {day} you will still have about", { day: shortDay(day) });
  if (paid()) return short ? t("On payday you will be short by about") : t("On payday you will still have about");
  return short ? t("At the end of the month you will be short by about") : t("At the end of the month you will still have about");
}
/** How it ends if spending goes on like this, as the second half of a sentence. */
export function outlook() {
  const left = Math.round(free().atPayday);
  const sum = euros(Math.abs(left));
  if (isShort(left)) return paid() ? t("you will be short by about {sum} on payday", { sum }) : t("you will be short by about {sum} at the end of the month", { sum });
  return paid() ? t("you will still have about {sum} on payday", { sum }) : t("you will still have about {sum} at the end of the month", { sum });
}
