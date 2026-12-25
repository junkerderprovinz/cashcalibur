import { today } from "./calendar.ts";
import { total, type Booking, type Expense, type Transfer } from "./data.ts";
import { daysBetween, joined, money } from "./format.ts";
import { state } from "./state.ts";
import { canBeRefund, isMine } from "./store.ts";

/** Splits an amount evenly the way the server does, with the odd cents going around from the booking's number on. */
export function evenly(amount: number, count: number, turn: number): number[] {
  const cents = Math.round(amount * 100);
  const rest = cents % count;
  return Array.from({ length: count }, (_, i) => (Math.floor(cents / count) + ((i + count - (turn % count)) % count < rest ? 1 : 0)) / 100);
}
export const isEven = (amounts: number[]) => Math.round((Math.max(...amounts) - Math.min(...amounts)) * 100) <= 1;
/** Gives everybody in `among` their part of a sum: what was typed for them, and an even part of the rest for the others. Once each has an amount of their own, the one typed first makes up the rest. `left` is what is missing from the sum, below zero when it is too much. */
export function shareOut(sum: number, among: string[], typed: [person: string, amount: number][], turn: number): { parts: Record<string, number>; left: number } {
  const cents = (amount: number) => Math.round(amount * 100);
  const own = typed.filter(([id]) => among.includes(id));
  const set = own.length === among.length ? own.slice(among.length > 1 ? 1 : 0) : own;
  const rest = cents(sum) - set.reduce((s, [, amount]) => s + cents(amount), 0);
  const others = among.filter((id) => !set.some(([own]) => own === id));
  const each = evenly(Math.max(0, rest) / 100, others.length, turn);
  const parts = Object.fromEntries([...set, ...others.map((id, i): [string, number] => [id, each[i]])]);
  return { parts, left: others.length && rest > 0 ? 0 : rest / 100 };
}

const me = () => state.person.id;
/** Those who can bear a part, in the order the server gives out the odd cents. */
export const members = () => state.people.filter((p) => p.joined).sort((a, b) => Number(a.id) - Number(b.id));
export const nameFor = (id: string) => (id === me() ? "Du" : state.people.find((p) => p.id === id)?.name || "Ohne Namen");
const toWhom = (id: string) => (id === me() ? "dir" : nameFor(id));
export const giveLine = (t: Transfer) => `${nameFor(t.from)} ${t.from === me() ? "gibst" : "gibt"} ${toWhom(t.to)}`;
export const givenLine = (t: Transfer) => `${nameFor(t.from)} ${t.from === me() ? "hast" : "hat"} ${toWhom(t.to)} gegeben`;

export const transfers = () => state.pot?.transfers ?? [];
export const isAbout = (t: Transfer, person: string) => t.from === person || t.to === person;
const mine = () => transfers().filter((t) => isAbout(t, me()));
/** The user's own transfers first. */
export const inOrder = () => [...mine(), ...transfers().filter((t) => !isAbout(t, me()))];
/** What the user gets, below zero for what they owe. */
export const owes = () => total(mine().map((t) => ({ amount: t.to === me() ? t.amount : -t.amount })));
export const standingLine = () => (owes() > 0 ? `Du bekommst ${money(owes())}` : owes() < 0 ? `Du schuldest ${money(-owes())}` : "Alles ausgeglichen");
export const withWhom = () => `${owes() > 0 ? "von" : "an"} ${joined(mine().map((t) => nameFor(t.from === me() ? t.to : t.from)))}`;

const RECENT = 45;
/** Money on the user's accounts that this transfer could be, the likeliest first. */
export function arrived(t: Transfer): Booking[] {
  if (t.to !== me()) return [];
  const taken = new Set(state.pot?.settlements.map((s) => s.booking));
  const own = new Set(state.accounts.filter(isMine).map((a) => a.id));
  const sender = nameFor(t.from).toLowerCase();
  const weight = (b: Booking) => (b.amount === t.amount ? 2 : 0) + (b.name.toLowerCase().includes(sender) ? 1 : 0);
  return state.bookings
    .filter((b) => canBeRefund(b) && !b.refundOf && !b.aside && b.amount <= t.amount && own.has(b.account) && !taken.has(b.id) && daysBetween(b.day, today()) <= RECENT && weight(b))
    .sort((a, b) => weight(b) - weight(a));
}

export function byMonth() {
  const months = Map.groupBy(state.pot?.expenses ?? [], (e: Expense) => e.day.slice(0, 7));
  return [...months].map(([month, list]) => ({ month, list, sum: total(list) }));
}
