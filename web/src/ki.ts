import { finished, thisMonth, today } from "./calendar.ts";
import { total, type Booking } from "./data.ts";
import { spentAll } from "./flows.ts";
import { count, currencySign, euros, money, monthName, relativeDay, shortDay } from "./format.ts";
import { named, plural, t } from "./i18n.ts";
import { monthRange } from "./periods.ts";
import { monthAfter, rhythmOf } from "./rhythm.ts";
import { state, type Sheet } from "./state.ts";
import { MANY, free, inMonth, isAlone, kindOf, payday, spentOn, usual } from "./store.ts";

export const questions = () => [t("Will my money last until payday?"), t("What has got more expensive?"), t("Where can I save?"), t("Can I afford {sign}300?", { sign: currencySign() }), t("Add {sign}12 at the bakery", { sign: currencySign() })];

export type Entry = Pick<Booking, "name" | "amount" | "category" | "sub" | "account" | "day">;
/** `month` is the one a sum is from, `since` the first of several that it adds up. */
export interface AnswerRow { name: string; value: string; category?: string; month?: string; since?: string }
/** What the assistant said, ready to be shown. `entry` is a booking to confirm. */
export interface Answer { text: string; rows?: AnswerRow[]; from: string; entry?: Entry }

/** The same as the server sends it, with its sums in euros. */
export interface Said {
  text?: string;
  rows: { kind: "month" | "more" | "usual" | "contract" | "payee" | "goal"; name: string; amount: number; category?: string; month?: string }[];
  from: { bookings: number; contracts: number; since: string | null };
  entry?: Omit<Entry, "name" | "category"> & { name: string | null; category?: string };
  missing?: "amount" | "account" | "day";
}
const NOTHING_YET = t("Nothing added yet");

/** Whoever dictates says what to enter, and the assistant takes a sentence as such only when it starts like an order. */
export const asOrder = (text: string) => (/^((bitte|please)\s+)?(trage?|buche?|notiere?|schreibe?|add|enter|note|log|record|write)\s/i.test(text) ? text : t("Add {text}", { text }));

export function told(said: Said): Answer {
  if (said.missing === "account") return { text: t("For that I need an account you keep by hand, for cash for example. You can create one under Accounts."), from: NOTHING_YET };
  if (said.missing === "day") return { text: t("I didn't understand the day. It's best to say it like this: “Add {sign}12 at the bakery on 20 December”.", { sign: currencySign() }), from: NOTHING_YET };
  if (said.missing) return { text: t("Sure. How much was it, and where? For example “Add {sign}12 at the bakery”.", { sign: currencySign() }), from: NOTHING_YET };
  if (said.entry) {
    const { entry } = said;
    const account = named(state.accounts.find((a) => a.id === entry.account)?.name ?? "");
    return { text: t("Shall I add it like this?"), entry: { ...entry, name: entry.name ?? (entry.amount < 0 ? t("Expense") : t("Income")), category: entry.category ?? null }, from: t("{day}, on {account}", { day: relativeDay(entry.day, today()), account }) };
  }
  const { bookings, contracts, since } = said.from;
  // Several months of one thing are told apart by the month, anything else by its name.
  const nameOf = (r: Said["rows"][number]) => {
    if (r.kind === "month" && r.month && said.rows.every((x) => x.name === r.name)) return monthName(r.month);
    return ["month", "more", "usual"].includes(r.kind) ? named(r.name) : r.name;
  };
  const values = { bookings: count(bookings), contracts: plural(contracts, "1 contract|based on", "{n} contracts|based on"), month: since ? monthName(since) : "" };
  const based = contracts
    ? since ? t("Based on {bookings} and {contracts} since {month}", values) : t("Based on {bookings} and {contracts}", values)
    : since ? t("Based on {bookings} since {month}", values) : t("Based on {bookings}", values);
  return {
    text: said.text ?? "",
    rows: said.rows.map((r) => ({ name: nameOf(r), value: valueOf(r), category: r.category, ...(r.kind === "payee" ? { since: r.month } : { month: r.month }) })),
    from: based,
  };
}
function valueOf({ kind, name, amount, month }: Said["rows"][number]) {
  if (kind === "more") return t("{sum} more", { sum: euros(amount) });
  if (kind === "usual") return t("usually {sum}", { sum: euros(amount) });
  if (kind === "contract") {
    const c = state.contracts.find((x) => x.name === name);
    return `${money(amount)} ${c ? rhythmOf(c)[2] : ""}`.trim();
  }
  return kind === "payee" ? t("{sum} since {month}", { sum: money(amount), month: monthName(month!) }) : euros(amount);
}

const above = (month: string) => state.categories.filter((c) => !c.kind).map((c) => ({ name: c.name, more: spentOn(c.name, month) - (usual(c.name) ?? Infinity) })).filter((c) => c.more >= 10).sort((a, b) => b.more - a.more);

/** Whether the money lasts and what cost more than usual, worked out here without the assistant. */
export function headline() {
  const { from, atPayday } = free();
  if (!from) return t("I need an account for that first.");
  const [first, second] = above(thisMonth());
  const sum = euros(Math.abs(atPayday));
  const lasts = atPayday >= 0
    ? payday().amount ? t("Your money will last until payday, with about {sum} left over.", { sum }) : t("Your money will last until the end of the month, with about {sum} left over.", { sum })
    : payday().amount ? t("It gets tight before payday, you'd be about {sum} short.", { sum }) : t("It gets tight before the end of the month, you'd be about {sum} short.", { sum });
  if (!first) return lasts;
  const more = second ? t("More than usual went on {first} and {second}.", { first: named(first.name), second: named(second.name) }) : t("More than usual went on {first}.", { first: named(first.name) });
  return `${lasts} ${more}`;
}

/** A month in one or two sentences, for when the assistant has nothing to say about it. */
export function review(month: string): Answer {
  const list = inMonth(month);
  const more = above(month);
  const out = euros(spentAll(monthRange(month)));
  const income = total(list.filter((b) => kindOf(b.category) === "in"));
  const sums = month === thisMonth() ? t("You've spent {out} in {month} so far.", { out, month: monthName(month) }) : t("In {month} you spent {out} and took in {income}.", { month: monthName(month), out, income: euros(income) });
  return {
    text: `${sums} ${more.length ? t("{category} is furthest above the usual, by {sum}.", { category: named(more[0].name), sum: euros(more[0].more) }) : t("No category is noticeably above the usual.")}`,
    rows: more.slice(0, 3).map((c) => ({ name: named(c.name), value: t("{sum} more", { sum: euros(c.more) }), category: c.name })),
    from: t("Based on {bookings}", { bookings: count(list.length) }),
  };
}

export interface Find { id: string; art: string; name: string; sub: string; to: Sheet }
/** Price rises, double payments and larger sums at a new place, until the user closes them. */
export function finds(): Find[] {
  const list = inMonth(thisMonth()).filter((b) => b.amount < 0 && !b.contract && !b.route && !b.split && !b.fix);
  const keyOf = (b: Booking) => `${b.day}|${b.amount}|${b.name}`;
  const same = Map.groupBy(list, keyOf);
  const twice = list.filter((b) => same.get(keyOf(b))![0] !== b);
  // In the first weeks every place is a new one.
  const fresh = finished().length ? list.filter((b) => b.amount <= -40 && !b.project && !kindOf(b.category) && isAlone(b)) : [];
  const dearer = state.contracts.filter((c) => c.before && c.before.amount < c.amount && c.before.until >= monthAfter(thisMonth(), -3));
  return [
    ...dearer.map((c): Find => ({ id: `teurer-${c.name}`, art: "z-diagramm", name: t("{name} has got more expensive", { name: c.name }), sub: t("{sum} more {often}", { sum: money(c.amount - c.before!.amount), often: rhythmOf(c)[2] }), to: { kind: "contract", id: c.name } })),
    ...twice.map((b): Find => ({ id: `doppelt-${b.id}`, art: "beleg", name: t("{name} twice?", { name: b.name }), sub: t("{sum} twice on {day}", { sum: money(-b.amount), day: shortDay(b.day) }), to: { kind: "booking", id: b.id } })),
    ...fresh.map((b): Find => ({ id: `neu-${b.id}`, art: "z-stern", name: t("{name} for the first time", { name: b.name }), sub: t("{sum} on {day}", { sum: money(-b.amount), day: shortDay(b.day) }), to: { kind: "booking", id: b.id } })),
  ].filter((f) => !state.seen.includes(f.id)).slice(0, MANY);
}
