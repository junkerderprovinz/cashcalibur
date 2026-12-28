import { finished, thisMonth, today } from "./calendar.ts";
import { total, type Booking } from "./data.ts";
import { spentAll } from "./flows.ts";
import { count, currencySign, euros, money, monthName, relativeDay, shortDay } from "./format.ts";
import { monthRange } from "./periods.ts";
import { monthAfter, rhythmOf } from "./rhythm.ts";
import { state, type Sheet } from "./state.ts";
import { MANY, free, inMonth, isAlone, kindOf, payday, spentOn, usual } from "./store.ts";

export const questions = () => ["Reicht mein Geld bis zum Gehalt?", "Was ist teurer geworden?", "Wo kann ich sparen?", `Kann ich mir 300 ${currencySign()} leisten?`, `Trag 12 ${currencySign()} beim Bäcker ein`];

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
const NOTHING_YET = "Noch nichts eingetragen";

/** Whoever dictates says what to enter, and the assistant takes a sentence as such only when it starts like an order. */
export const asOrder = (text: string) => (/^(bitte\s+)?(trage?|buche?|notiere?|schreibe?)\s/i.test(text) ? text : `Trag ${text} ein`);

export function told(said: Said): Answer {
  if (said.missing === "account") return { text: "Dafür brauche ich ein Konto, das du von Hand führst, etwa für Bargeld. Das legst du bei den Konten an.", from: NOTHING_YET };
  if (said.missing === "day") return { text: `Den Tag habe ich nicht verstanden. Sag es am besten so: „Trag am 20. Dezember 12 ${currencySign()} beim Bäcker ein“.`, from: NOTHING_YET };
  if (said.missing) return { text: `Gern. Wie viel war es denn, und wo? Zum Beispiel „Trag 12 ${currencySign()} beim Bäcker ein“.`, from: NOTHING_YET };
  if (said.entry) {
    const { entry } = said;
    const account = state.accounts.find((a) => a.id === entry.account)?.name;
    return { text: "Soll ich das so eintragen?", entry: { ...entry, name: entry.name ?? (entry.amount < 0 ? "Ausgabe" : "Einnahme"), category: entry.category ?? null }, from: `${relativeDay(entry.day, today())}, auf ${account}` };
  }
  const { bookings, contracts, since } = said.from;
  // Several months of one thing are told apart by the month, anything else by its name.
  const named = (r: Said["rows"][number]) => (r.kind === "month" && r.month && said.rows.every((x) => x.name === r.name) ? monthName(r.month) : r.name);
  return {
    text: said.text ?? "",
    rows: said.rows.map((r) => ({ name: named(r), value: valueOf(r), category: r.category, ...(r.kind === "payee" ? { since: r.month } : { month: r.month }) })),
    from: `Aus ${count(bookings)}${contracts ? ` und ${contracts === 1 ? "1 Vertrag" : `${contracts} Verträgen`}` : ""}${since ? ` seit ${monthName(since)}` : ""}`,
  };
}
function valueOf({ kind, name, amount, month }: Said["rows"][number]) {
  if (kind === "more") return `${euros(amount)} mehr`;
  if (kind === "usual") return `sonst ${euros(amount)}`;
  if (kind === "contract") {
    const c = state.contracts.find((x) => x.name === name);
    return `${money(amount)} ${c ? rhythmOf(c)[2] : ""}`.trim();
  }
  return kind === "payee" ? `${money(amount)} seit ${monthName(month!)}` : euros(amount);
}

const above = (month: string) => state.categories.filter((c) => !c.kind).map((c) => ({ name: c.name, more: spentOn(c.name, month) - (usual(c.name) ?? Infinity) })).filter((c) => c.more >= 10).sort((a, b) => b.more - a.more);

/** Whether the money lasts and what cost more than usual, worked out here without the assistant. */
export function headline() {
  const { from, atPayday } = free();
  if (!from) return "Dafür brauche ich erst ein Konto.";
  const end = payday().amount ? "Gehalt" : "Monatsende";
  const [first, second] = above(thisMonth());
  const lasts = atPayday >= 0 ? `Dein Geld reicht bis zum ${end}, etwa ${euros(atPayday)} bleiben übrig.` : `Vor dem ${end} wird es knapp, dir würden etwa ${euros(-atPayday)} fehlen.`;
  return first ? `${lasts} Mehr als sonst ging für ${first.name}${second ? ` und ${second.name}` : ""} weg.` : lasts;
}

/** A month in one or two sentences, for when the assistant has nothing to say about it. */
export function review(month: string): Answer {
  const list = inMonth(month);
  const more = above(month);
  const out = euros(spentAll(monthRange(month)));
  const income = total(list.filter((b) => kindOf(b.category) === "in"));
  const sums = month === thisMonth() ? `Bis heute hast du im ${monthName(month)} ${out} ausgegeben.` : `Im ${monthName(month)} hast du ${out} ausgegeben und ${euros(income)} eingenommen.`;
  return {
    text: `${sums} ${more.length ? `Am meisten über dem Üblichen liegt ${more[0].name} mit ${euros(more[0].more)}.` : "Keine Kategorie liegt nennenswert über dem Üblichen."}`,
    rows: more.slice(0, 3).map((c) => ({ name: c.name, value: `${euros(c.more)} mehr`, category: c.name })),
    from: `Aus ${count(list.length)}`,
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
    ...dearer.map((c): Find => ({ id: `teurer-${c.name}`, art: "z-diagramm", name: `${c.name} ist teurer geworden`, sub: `${money(c.amount - c.before!.amount)} mehr ${rhythmOf(c)[2]}`, to: { kind: "contract", id: c.name } })),
    ...twice.map((b): Find => ({ id: `doppelt-${b.id}`, art: "beleg", name: `Zweimal ${b.name}?`, sub: `Zweimal ${money(-b.amount)} am ${shortDay(b.day)}`, to: { kind: "booking", id: b.id } })),
    ...fresh.map((b): Find => ({ id: `neu-${b.id}`, art: "z-stern", name: `Zum ersten Mal ${b.name}`, sub: `${money(-b.amount)} am ${shortDay(b.day)}`, to: { kind: "booking", id: b.id } })),
  ].filter((f) => !state.seen.includes(f.id)).slice(0, MANY);
}
