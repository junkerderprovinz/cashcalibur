import { today } from "./calendar.ts";
import type { Account, Bank } from "./data.ts";
import { daysBetween, shortDay } from "./format.ts";
import { locale, plural, t } from "./i18n.ts";

/** An access that ends within a week has to be allowed again soon. */
const SOON = 7;
/** How long the access still lasts, once that is worth a word. */
export function soon(b: Bank): string | undefined {
  if (!b.until) return;
  const days = daysBetween(today(), b.until);
  return days > SOON ? undefined : days < 0 ? t("expired") : days === 0 ? t("ends today") : plural(days, "1 day left", "{n} days left");
}
/** Troubles that last until the user does something about them. */
const LOCKED = ["access_missing", "access_expired", "access_refused", "pin_wrong", "access_locked", "confirm_needed", "product_missing", "product_refused", "enable_missing"];
export const isCut = (b: Bank) => !!b.trouble && LOCKED.includes(b.trouble);
/** When a bank was last asked. */
export const fetched = (b: Bank, now = Date.now()) => (b.synced ? ago(b.synced, now) : t("never"));
/** Where the balance of an account is from, with the bank that brings it. */
export const balanceFrom = (a: Account, bank?: Bank) => (bank ? t("updated {when}", { when: fetched(bank) }) : a.bank === null ? t("entered by you") : t("no longer connected"));
/** A moment the way somebody would say it. */
export function ago(moment: string, now = Date.now()) {
  const at = new Date(moment);
  const minutes = Math.floor((now - at.getTime()) / 60_000);
  if (minutes < 2) return t("just now");
  if (minutes < 60) return t("{n} minutes ago", { n: minutes });
  const day = at.toLocaleDateString("sv");
  const time = at.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
  const days = daysBetween(day, today());
  return days <= 0 ? t("today, {time}", { time }) : days === 1 ? t("yesterday, {time}", { time }) : t("on {day}", { day: shortDay(day) });
}
