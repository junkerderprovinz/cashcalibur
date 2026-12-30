import { state } from "./state.ts";
import { thisMonth } from "./calendar.ts";
import { language, locale, plural, t } from "./i18n.ts";

const made = new Map<string, Intl.NumberFormat>();
function inCurrency(digits: number, currency = state.currency) {
  const key = currency + digits;
  if (!made.has(key)) made.set(key, new Intl.NumberFormat(locale, { style: "currency", currency, maximumFractionDigits: digits, minimumFractionDigits: Math.min(digits, 2), signDisplay: "negative" }));
  return made.get(key)!;
}
const sum = (n: number, digits: number, currency?: string) => inCurrency(digits, currency).format(n);
/** The sign of the main currency, and its name for screen readers. */
export const currencySign = () => inCurrency(0).formatToParts(0).find((p) => p.type === "currency")!.value;
export const currencyName = () => new Intl.DisplayNames(locale, { type: "currency" }).of(state.currency)!;
const day = (iso: string) => new Date(`${iso}T12:00:00`);
/** Another person can have stored a day that no calendar has, and formatting it would throw. */
const fmt = (iso: string, o: Intl.DateTimeFormatOptions) => (Number.isNaN(day(iso).getTime()) ? t("unknown") : new Intl.DateTimeFormat(locale, o).format(day(iso)));
/** Past years are named, the running one goes without saying. */
const past = (iso: string, o: Intl.DateTimeFormatOptions): Intl.DateTimeFormatOptions => (iso < thisMonth().slice(0, 4) ? { ...o, year: "numeric" } : o);

const mask = (s: string) => (state.hide ? s.replace(/[\d.,]*\d/, "•••") : s).replace("-", "\u2212");
export const money = (n: number) => mask(sum(n, 2));
export const foreign = (n: number, currency: string) => mask(sum(n, 2, currency));
export const euros = (n: number) => mask(sum(n, 0));
/** Names the cents only where there are some. */
export const exact = (n: number) => (Number.isInteger(n) ? euros : money)(n);
/** A price below one shows its first four digits that are not zero, since a coin can cost a fraction of a cent. */
export const price = (n: number) => mask(sum(n, n > 0 && n < 1 ? 3 - Math.floor(Math.log10(n)) : 2));
export const signed = (n: number) => (n > 0 ? "+" : "") + money(n);
export const coins = (n: number, sign: string) => `${mask(n.toLocaleString(locale, { maximumFractionDigits: 8 }))} ${sign}`;
export const longDay = (iso: string) => fmt(iso, past(iso, { weekday: "long", day: "numeric", month: "long" }));
export const shortDay = (iso: string) => fmt(iso, past(iso, { day: "numeric", month: "long" }));
export const tinyDay = (iso: string) => (language === "de" ? `${Number(iso.slice(8))}.${Number(iso.slice(5, 7))}.` : `${Number(iso.slice(8))}/${Number(iso.slice(5, 7))}`);
export const monthName = (ym: string) => fmt(`${ym}-01`, past(ym, { month: "long" }));
/** Months ahead can lie years away, so any year but this one is named. */
export const farMonth = (ym: string) => fmt(`${ym}-01`, ym.slice(0, 4) === thisMonth().slice(0, 4) ? { month: "long" } : { month: "long", year: "numeric" });
export const farDay = (iso: string) => fmt(iso, { day: "numeric", month: "long", year: "numeric" });
export const monthShort = (ym: string) => fmt(`${ym}-01`, { month: "short" }).slice(0, 3);
export const daysBetween = (a: string, b: string) => Math.round((day(b).getTime() - day(a).getTime()) / 864e5);
export function relativeDay(iso: string, today: string) {
  const d = daysBetween(today, iso);
  return d === 0 ? t("Today") : d === -1 ? t("Yesterday") : d === 1 ? t("Tomorrow") : longDay(iso);
}
/** The size of a file as systems with units of a thousand show it. */
export const fileSize = (bytes: number) => (bytes < 1e6 ? `${Math.ceil(bytes / 1e3)} KB` : `${(bytes / 1e6).toLocaleString(locale, { maximumFractionDigits: 1 })} MB`);
export const count = (n: number) => plural(n, "1 transaction", "{n} transactions");
export const joined = (names: string[]) => new Intl.ListFormat(locale).format(names);
const GROUPS = "[1-9]\\d{0,2}";
const GERMAN = new RegExp(`^-?(\\d*|${GROUPS}(\\.\\d{3})+)(,\\d*)?$`);
const ENGLISH = new RegExp(`^-?(\\d*|${GROUPS}(,\\d{3})+)(\\.\\d*)?$`);
const readers: [RegExp, (s: string) => number][] = [[GERMAN, (s) => Number(s.replace(/\./g, "").replace(",", "."))], [ENGLISH, (s) => Number(s.replace(/,/g, ""))]];
if (language === "en") readers.reverse();
/** Reads a typed amount. The mark that groups thousands in the language of the app does so where it can, as in 1.250 in German, and is the decimal mark in 12.50. Marks that fit neither way give NaN. */
export const toNumber = (s: string) => readers.find(([way]) => way.test(s))?.[1](s) ?? NaN;
/** Reads a percentage, which has no thousands. */
export const toRate = (s: string) => Number(/^\d*[.,]?\d*$/.test(s) ? s.replace(",", ".") : NaN);
export const plainAmount = (n: number) => n.toFixed(2).replace(".", language === "de" ? "," : ".");
/** An amount as somebody would type it. */
export const asTyped = (n: number) => plainAmount(n).replace(/[.,]00$/, "");
const grouped = new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
/** Whether a search means this amount, with or without its sign, its currency and the dots between thousands. */
export function hasAmount(search: string, amount: number) {
  const typed = search.toUpperCase().replace(/[-+\u2212\s]/g, "").replace(currencySign().toUpperCase(), "");
  const n = Math.abs(amount);
  return /^[\d.,]*\d[\d.,]*$/.test(typed) && (toNumber(typed) === n || [plainAmount(n), grouped.format(n)].some((s) => s.includes(typed)));
}
