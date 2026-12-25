import { today } from "./calendar.ts";
import type { Account, Bank } from "./data.ts";
import { daysBetween, shortDay } from "./format.ts";

/** An access that ends within a week has to be allowed again soon. */
const SOON = 7;
/** How long the access still lasts, once that is worth a word. */
export function soon(b: Bank): string | undefined {
  if (!b.until) return;
  const days = daysBetween(today(), b.until);
  return days > SOON ? undefined : days < 0 ? "abgelaufen" : days === 0 ? "nur noch heute" : `noch ${days === 1 ? "1 Tag" : `${days} Tage`}`;
}
/** Troubles that last until the user does something about them. */
const LOCKED = ["access_missing", "access_expired", "access_refused", "pin_wrong", "access_locked", "confirm_needed", "product_missing", "product_refused", "enable_missing"];
export const isCut = (b: Bank) => !!b.trouble && LOCKED.includes(b.trouble);
/** When a bank was last asked. */
export const fetched = (b: Bank, now = Date.now()) => (b.synced ? ago(b.synced, now) : "noch nie");
/** Where the balance of an account is from, with the bank that brings it. */
export const balanceFrom = (a: Account, bank?: Bank) => (bank ? `abgerufen ${fetched(bank)}` : a.bank === null ? "von dir eingetragen" : "nicht mehr verbunden");
/** A moment the way somebody would say it. */
export function ago(moment: string, now = Date.now()) {
  const at = new Date(moment);
  const minutes = Math.floor((now - at.getTime()) / 60_000);
  if (minutes < 2) return "gerade eben";
  if (minutes < 60) return `vor ${minutes} Minuten`;
  const day = at.toLocaleDateString("sv");
  const time = at.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" });
  const days = daysBetween(day, today());
  return days <= 0 ? `heute, ${time}` : days === 1 ? `gestern, ${time}` : `am ${shortDay(day)}`;
}
