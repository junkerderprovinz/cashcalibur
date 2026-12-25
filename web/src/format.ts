import { state } from "./state.ts";
import { thisMonth } from "./calendar.ts";

const made = new Map<string, Intl.NumberFormat>();
function sum(n: number, digits: number) {
  const key = state.currency + digits;
  if (!made.has(key)) made.set(key, new Intl.NumberFormat("de-DE", { style: "currency", currency: state.currency, maximumFractionDigits: digits, minimumFractionDigits: Math.min(digits, 2), signDisplay: "negative" }));
  return made.get(key)!.format(n);
}
const day = (iso: string) => new Date(`${iso}T12:00:00`);
const fmt = (iso: string, o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat("de-DE", o).format(day(iso));
/** Past years are named, the running one goes without saying. */
const past = (iso: string, o: Intl.DateTimeFormatOptions): Intl.DateTimeFormatOptions => (iso < thisMonth().slice(0, 4) ? { ...o, year: "numeric" } : o);

const mask = (s: string) => (state.hide ? s.replace(/[\d.,]*\d/, "•••") : s).replace("-", "\u2212");
export const money = (n: number) => mask(sum(n, 2));
export const euros = (n: number) => mask(sum(n, 0));
/** A price below one shows its first four digits that are not zero, since a coin can cost a fraction of a cent. */
export const price = (n: number) => mask(sum(n, n > 0 && n < 1 ? 3 - Math.floor(Math.log10(n)) : 2));
export const signed = (n: number) => (n > 0 ? "+" : "") + money(n);
export const coins = (n: number, sign: string) => `${mask(n.toLocaleString("de-DE", { maximumFractionDigits: 8 }))} ${sign}`;
export const longDay = (iso: string) => fmt(iso, past(iso, { weekday: "long", day: "numeric", month: "long" }));
export const shortDay = (iso: string) => fmt(iso, past(iso, { day: "numeric", month: "long" }));
export const tinyDay = (iso: string) => `${Number(iso.slice(8))}.${Number(iso.slice(5, 7))}.`;
export const monthName = (ym: string) => fmt(`${ym}-01`, past(ym, { month: "long" }));
/** Months ahead can lie years away, so any year but this one is named. */
export const farMonth = (ym: string) => fmt(`${ym}-01`, ym.slice(0, 4) === thisMonth().slice(0, 4) ? { month: "long" } : { month: "long", year: "numeric" });
export const farDay = (iso: string) => fmt(iso, { day: "numeric", month: "long", year: "numeric" });
export const monthShort = (ym: string) => fmt(`${ym}-01`, { month: "short" }).slice(0, 3);
export const daysBetween = (a: string, b: string) => Math.round((day(b).getTime() - day(a).getTime()) / 864e5);
export function relativeDay(iso: string, today: string) {
  const d = daysBetween(today, iso);
  return d === 0 ? "Heute" : d === -1 ? "Gestern" : d === 1 ? "Morgen" : longDay(iso);
}
export const count = (n: number) => (n === 1 ? "1 Buchung" : `${n} Buchungen`);
export const toNumber = (s: string) => Number(s.replace(/\./g, "").replace(",", "."));
export const plainAmount = (n: number) => n.toFixed(2).replace(".", ",");
