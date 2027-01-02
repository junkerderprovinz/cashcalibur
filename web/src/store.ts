import { createEffect, createMemo, createRoot, createSignal, untrack } from "solid-js";
import { confirmed } from "./access.ts";
import { finished, thisMonth, today } from "./calendar.ts";
import { INCOME, moved, total, type Account, type Booking, type Contract, type Expected } from "./data.ts";
import { daysBetween, farMonth, hasAmount, money, shortDay } from "./format.ts";
import { isRunning } from "./guarantee.ts";
import { named, t } from "./i18n.ts";
import { given } from "./persons.ts";
import { dayIn, dayOpen } from "./rhythm.ts";
import { SPANS, lastMonths, monthRange, monthsOf, nextDayOf, thisYear, within, type Range, type Span } from "./periods.ts";
import { sentence } from "./refusals.ts";
import { SHARES, everyday, shareOf, type Share } from "./sorts.ts";
import { WHOLE, act, arrange, lastUndo, send, set, state, type Filter, type Ki, type Place, type Prefs, type Sheet } from "./state.ts";
import { bothNames } from "./stored-names.ts";
import { countsForTax } from "./tax.ts";
import { Refused } from "./wire.ts";

export const open = (sheet: Sheet) => set({ sheet });
export const close = () => set({ sheet: null });
/** Whether the assistant may look at a booking, which whoever holds its account decides. */
export const confided = (b: { account: string | null }) => !!state.ki.on && !state.accounts.find((a) => a.id === b.account)?.withheld;
/** Finds a thing by its name and keeps to its id from then on, so a window stays with it when another device renames it. */
export function held<T extends { id?: string; name: string }>(list: () => T[], name: string | undefined) {
  const id = untrack(() => list().find((x) => x.name === name)?.id);
  return () => (id === undefined ? undefined : list().find((x) => x.id === id));
}
/** Shuts a window whose thing another device has deleted. */
export const closeWithout = (thing: () => unknown) => createEffect(() => { if (!thing()) close(); });

let timer = 0;
export const unsay = () => { clearTimeout(timer); set({ toast: null, undo: null }); };
/** Starts the time over that the toast stays. With a button on it that is long enough to get there without a pointer. */
export function linger() {
  clearTimeout(timer);
  timer = window.setTimeout(unsay, state.undo ? 20_000 : 4000);
}
/** Keeps the toast while the pointer or the focus is on it. */
export const holdToast = () => clearTimeout(timer);
function show(toast: string, undo: string | null) {
  set({ toast, undo });
  linger();
}
export const say = (toast: string) => show(toast, null);
/** Says what has just been changed, with a button that takes it back. */
export const sayDone = (toast: string) => show(toast, lastUndo);
export async function takeBack() {
  const id = state.undo;
  if (!id) return;
  unsay();
  if (await tell({ do: "undo", id })) say(t("Everything is back the way it was."));
}
/** Runs something that can be refused. The reason goes to the user, and the answer is then missing. */
export async function attempt<T>(run: Promise<T>): Promise<T | undefined> {
  try {
    return await run;
  } catch (e) {
    // Nobody is left to read it after a sign-out.
    if (state.person.id) say(sentence((e as Refused).code));
  }
}
/** Sends a new thing by its name and remembers that name while nobody knows whether it arrived. What carries it by then came from here, so the next press changes it. */
export function useSent() {
  const [sent, setSent] = createSignal<string>();
  const send = <T>(name: string, run: Promise<T>) => attempt(run.catch((e: Refused) => {
    if (e.code === "offline") setSent(name);
    throw e;
  }));
  return { sent, send };
}
/** A command whose refusal is told by itself. Resolves to whether it went through. */
export const tell = (command: Parameters<typeof act>[0]) => attempt(act(command).then(() => true));
/** The same for one that can ask for the password first. */
export const tellConfirmed = (command: Parameters<typeof act>[0]) => attempt(confirmed(() => act(command).then(() => true)));

/** Fetches what is new at a bank and says how it went. A bank can deliver a part and still be in trouble. */
export const fetchNow = (bank: string) => attempt(send(`banks/${encodeURIComponent(bank)}/fetch`, {}).then(() => {
  const now = state.banks.find((b) => b.name === bank);
  if (now?.trouble) throw new Refused(now.trouble);
  say(now?.loading ? t("Older transactions are still coming in, that can take a few minutes.") : t("Everything is up to date."));
  return true;
}));

export const prefer = (patch: Partial<Prefs>) => attempt(arrange(patch).then(() => true));
type KiPatch = Partial<Ki> & { key?: string };
export const setKi = (patch: KiPatch) => tellConfirmed({ do: "ki", patch });
/** Switches the assistant on at a service. The server takes a task it never heard of as off, so every switch goes along as it is shown. */
export function connectKi(service: KiPatch) {
  const { ask, review, sort, notes, receipts, finds, saving, entry } = state.ki;
  return setKi({ on: true, ask, review, sort, notes, receipts, finds, saving, entry, ...service });
}

/** What a refund can belong to. */
const isPurchase = (b: Booking) => b.amount < 0 && !b.aside && !b.contract && !!b.category && !kindOf(b.category);
const index = createRoot(() => {
  const months = createMemo(() => {
    const map = new Map<string, Booking[]>();
    for (const b of state.bookings) {
      const month = b.day.slice(0, 7);
      if (!map.get(month)?.push(b)) map.set(month, [b]);
    }
    return map;
  });
  const byId = createMemo(() => new Map(state.bookings.map((b) => [b.id, b])));
  const refunds = createMemo(() => Map.groupBy(state.bookings.filter((b) => b.refundOf), (b) => b.refundOf!));
  const byName = createMemo(() => Map.groupBy(state.bookings, (b) => b.name));
  const purchases = createMemo(() => Map.groupBy(state.bookings.filter(isPurchase), (b) => b.name));
  const debits = createMemo(() => {
    const map = new Map<string, Booking>();
    for (const b of state.bookings) if (b.contract && !map.has(b.contract)) map.set(b.contract, b);
    return map;
  });
  return { months, byId, refunds, byName, purchases, debits };
});
export const bookingOf = (id: string) => index.byId().get(id);
export const inMonth = (month: string) => index.months().get(month) ?? [];
export const bookingsIn = (r: Range) => [...index.months()].filter(([m]) => m >= r.from.slice(0, 7) && m <= r.to.slice(0, 7)).flatMap(([, list]) => list).filter((b) => b.day >= r.from && b.day <= r.to);
/** The same without those a bank has dated ahead. */
export const bookedIn = (r: Range) => bookingsIn(r).filter((b) => b.day <= today());
/** The contract a booking belongs to. A divided debit carries it on its first part only. */
export const contractOf = (b: Pick<Booking, "contract" | "split">) => b.contract ?? (b.split && bookingOf(b.split.id)?.contract);
/** The latest debit of a contract. */
export const lastDebit = (contract: string) => index.debits().get(contract);
/** Whether nothing else was booked under this name. */
export const isAlone = (b: Booking) => index.byName().get(b.name)?.length === 1;
/** Bookings of the same name. Corrections have none, so nothing ties them together. */
const related = (b: Booking) => (b.name ? index.byName().get(b.name)!.filter((x) => x.id !== b.id) : []);
/** This booking and those that move along with it. A transfer is there once on each account and counts once, and a refund stays with its purchase. */
export const alikeOf = (own: Booking) => [own, ...related(own).filter((b) =>
  own.route ? routeOf(b) === routeOf(own) && (b.amount < 0) === (own.amount < 0) : !b.route && !b.fix && (!b.refundOf || bookingOf(b.refundOf)?.name === own.name))];

export async function sortBooking(id: string, place: Place, always: boolean) {
  const own = bookingOf(id)!;
  const others = always && !own.route ? alikeOf(own).filter((b) => b !== own && (b.category !== place.category || b.sub !== place.sub)).length : 0;
  const done = await tell({ do: "sort", id, place, always });
  const values = { name: nameOfBooking(own), place: named(place.sub ?? place.category) };
  if (done) sayDone(others ? t("{name} now counts towards {place}, earlier ones too.", values) : t("{name} now counts towards {place}.", values));
  return done;
}
const LETTER = /[\p{Alphabetic}\p{N}]/u;
/** Whether the word of a rule is in a name. Up to four letters it has to stand alone there, or "Obi" would be in every "mobil". */
export function holds(name: string, word: string) {
  const [text, key] = [name.toLowerCase(), word.toLowerCase()];
  if ([...key].length > 4) return text.includes(key);
  for (let at = text.indexOf(key); at >= 0; at = text.indexOf(key, at + 1)) {
    if (!LETTER.test(text[at - 1] ?? "") && !LETTER.test(text[at + key.length] ?? "")) return true;
  }
  return false;
}
export const wordsOf = (r: { name: string; also?: string[] }) => [r.name, ...(r.also ?? [])];
/** The longest word knows best, and of two as long the first by the alphabet. */
const byWeight = (a: string, b: string) => b.length - a.length || (a < b ? -1 : 1);
const heaviest = (name: string, words: string[]) => words.filter((w) => holds(name, w)).map((w) => w.toLowerCase()).sort(byWeight)[0];
/** The rule a name falls under. */
export const ruleFor = (name: string) => state.rules.map((rule) => ({ rule, word: heaviest(name, wordsOf(rule)) })).filter((r) => r.word).sort((a, b) => byWeight(a.word, b.word))[0]?.rule;
/** The bookings a rule with these words decides on. Those with a weightier word in another rule belong to that one. */
export const ruleHits = (words: string[], id?: string) => state.bookings.filter((b) => {
  const word = b.contract || b.route || b.fix || b.refundOf ? undefined : heaviest(b.name, words);
  return word && !state.rules.some((r) => r.id !== id && byWeight(heaviest(b.name, wordsOf(r)) ?? "", word) < 0);
});

/** Everything that came back for a purchase. */
export const backFor = (id: string) => index.refunds().get(id) ?? [];
export const stillPaid = (b: Booking) => Math.round((-b.amount - total(backFor(b.id))) * 100) / 100;
/** Whether money that came in can belong to a purchase. */
export const canBeRefund = (b: Booking) => b.amount > 0 && !b.route && !b.fix && !b.position && b.sub !== "Gehalt";
const fits = (b: Booking, p: Booking) => p.day <= b.day && stillPaid(p) >= b.amount;
/** The purchases a refund fits, newest first. It may be only part of what was paid. */
export const purchasesFor = (b: Booking) => state.bookings.filter((p) => isPurchase(p) && fits(b, p));
export const refundsFor = (p: Booking) => state.bookings.filter((b) => canBeRefund(b) && !b.refundOf && b.day >= p.day && b.amount <= stillPaid(p));
const REFUND_DAYS = 60;
/** The same shop took money in the weeks before. */
export function refundIdea(b: Booking) {
  if (!canBeRefund(b) || b.refundOf !== undefined) return;
  const since = nextDayOf(b.day, -REFUND_DAYS);
  return index.purchases().get(b.name)?.find((p) => p.day >= since && fits(b, p));
}
/** The overview stops here, because somebody else can fill a shared account without end. */
export const MANY = 100;
/** Money of the last weeks that a shop has probably sent back. */
export function refundIdeas() {
  const since = nextDayOf(today(), -REFUND_DAYS);
  const unclear = state.bookings.filter((b) => b.day >= since && canBeRefund(b) && b.refundOf === undefined && index.purchases().has(b.name));
  return unclear.slice(0, MANY).flatMap((b) => { const to = refundIdea(b); return to ? [{ b, to }] : []; });
}
export async function linkRefund(id: string, to: string) {
  const [b, p] = [bookingOf(id)!, bookingOf(to)!];
  const done = await tell({ do: "linkRefund", id, to });
  if (done) sayDone(t("{amount} from {shop} counts as a refund.", { amount: money(b.amount), shop: p.name }));
  return done;
}
export type BookingPatch = Partial<Pick<Booking, "note" | "aside" | "fix" | "project">> & { art?: string | null; guarantee?: string | null; tax?: boolean | null };
export const patchBooking = (id: string, patch: BookingPatch) => tell({ do: "patchBooking", id, ...patch });

let sending: Promise<unknown> = Promise.resolve();
/** Whatever travels as a whole waits for the change before it and builds on what that brought back, so two quick taps never undo each other. */
export const inTurn = <T>(run: () => Promise<T>) => {
  const next = sending.then(run);
  sending = next.catch(() => undefined);
  return next;
};
export const patchContract = (id: string, patch: (c: Contract) => Partial<Contract>) => inTurn(async () => {
  const c = state.contracts.find((x) => x.id === id);
  return c && tell({ do: "putContract", was: c.name, contract: { ...c, ...patch(c) } });
});

/** The next salary, or the end of the month while none is known. */
export function payday(): Expected {
  const salary = state.upcoming.find((u) => u.category === INCOME && u.amount > 0);
  const last = dayIn(thisMonth(), 31);
  return salary ?? { id: "", name: t("End of the month"), day: last, due: last, amount: 0, category: null, account: "" };
}
/** Every debit that is still open before the salary, or up to the last day of the month while none is known. */
export function due() {
  const { day, amount } = payday();
  return state.upcoming.filter((u) => u.amount < 0 && (!amount || u.due < day));
}
/** Whether an expected debit is only known by its month. */
export const isVague = (b: Pick<Expected, "contract">) => state.contracts.some((c) => c.name === b.contract && dayOpen(c));
export const dayOf = (b: Pick<Expected, "day" | "contract">) => (isVague(b) ? farMonth(b.day.slice(0, 7)) : shortDay(b.day));
/** What is still to come has its page as a contract, or a window that says what to expect. */
export const openComing = (b: Pick<Expected, "id" | "contract">) => open(b.contract ? { kind: "contract", id: b.contract } : { kind: "coming", id: b.id });
export const kindOf = (category: string | null) => state.categories.find((c) => c.name === category)?.kind;
export const active = () => state.accounts.filter((a) => !a.archived);
export const isMine = (a: Account) => a.holder === state.person.id;
/** My accounts that somebody can be shown, and the archived ones that are shared with them already. */
export const shareable = (person: string) => state.accounts.filter((a) => isMine(a) && (!a.archived || given(a).includes(person)));
/** A correction has no name of its own. */
export const nameOfBooking = (b: Pick<Booking, "name" | "fix">) => b.name || t("Correction");
/** The note a booking shows, and whether the assistant wrote it. */
export function noteOf(b: Booking): { text: string; ki: boolean } {
  if (b.note !== undefined) return { text: b.note, ki: false };
  return state.ki.on && state.ki.notes && b.hint ? { text: b.hint, ki: true } : { text: "", ki: false };
}
/** The category the assistant suggests for a booking without one. */
export const ideaOf = (b: Booking) => (state.ki.on && state.ki.sort && !b.category && !b.fix ? b.idea : undefined);
export interface Suggested { name: string; place: Place; ids: string[] }
/** What the assistant suggests for all bookings without a category, the most common first. */
export function suggested(): Suggested[] {
  const groups = new Map<string, Suggested>();
  for (const b of state.bookings) {
    const idea = ideaOf(b);
    if (!idea) continue;
    const key = JSON.stringify([b.name, idea.category, idea.sub]);
    const group = groups.get(key);
    if (group) group.ids.push(b.id);
    else groups.set(key, { name: b.name, place: { category: idea.category, sub: idea.sub }, ids: [b.id] });
  }
  return [...groups.values()].sort((a, b) => b.ids.length - a.ids.length || a.name.localeCompare(b.name));
}
/** The way of a transfer, such as "Girokonto > Tagesgeld". */
export function routeOf(b: Booking) {
  const name = (id: string | null) => (id === null ? t("Another account") : named(state.accounts.find((a) => a.id === id)?.name ?? "") || t("Deleted account"));
  return b.route && `${name(b.route[0])} > ${name(b.route[1])}`;
}
/** Whether a booking has the word in its name, its place, a note or its amount. The word comes in small letters. */
export const mentions = (b: Booking, word: string) => [nameOfBooking(b), ...bothNames(b.category ?? (b.fix ? "" : "Ohne Kategorie")), ...bothNames(b.sub), noteOf(b).text, b.purpose, routeOf(b)].join(" ").toLowerCase().includes(word) || hasAmount(word, b.amount);
/** Whether the list of bookings shows this one, after accounts, filter and search. */
export function listed(b: Booking) {
  const { filter, find, off, archive, accounts } = state;
  const q = find.trim().toLowerCase();
  return !off.includes(b.account) && (archive || !accounts.find((a) => a.id === b.account)?.archived) &&
    (!filter.category || (b.fix ? "Korrektur" : (b.category ?? "Ohne Kategorie")) === filter.category) && (!filter.sub || (b.sub ?? WHOLE) === filter.sub) && (!filter.month || b.day.startsWith(filter.month)) && (!filter.range || (b.day >= filter.range.from && b.day <= filter.range.to)) && (!filter.guarantee || isRunning(b)) && (!filter.tax || countsForTax(b)) &&
    (!q || mentions(b, q));
}
/** Opens the list with just these bookings, or with those of one account. Archived accounts count in every sum a filter comes from, so they show as well. */
export function showBookings(filter: Filter, account?: string) {
  const archive = account ? state.accounts.find((a) => a.id === account)?.archived : Object.values(filter).some(Boolean) && state.accounts.some((a) => a.archived);
  set({ filter, find: "", off: account ? state.accounts.filter((a) => a.id !== account).map((a) => a.id) : [], archive: !!archive });
  location.hash = "/buchungen";
}

/** What the evaluation adds up. Until somebody chooses, that is the running month. */
export const range = () => state.range ?? monthRange(thisMonth());
export const setMonth = (month: string) => set({ range: monthRange(month), focus: null });
export const setRange = (r: Range) => set({ range: r, focus: null });
export const setFocus = (focus: string | null) => set({ focus });
/** The days the pages add up: the picked month where there is one, otherwise the whole range. */
export const shownRange = () => (state.focus && monthsOf(range()).includes(state.focus) ? within(range(), state.focus) : range());
/** The filter that shows the bookings of these days. */
export const filterOf = (r: Range): Filter => (r.kind === "month" ? { month: r.from.slice(0, 7) } : { range: r });
/** Which choice of time a filter stands for. */
export function spanOf({ month, range }: Filter): Span {
  if (month) return month === thisMonth() ? "month" : "one";
  return range ? (SPANS.find(([span]) => span === range.kind)?.[0] ?? "own") : "all";
}
/** The part of a filter that a choice of time sets. A stretch of your own starts with the days that are shown. */
export function spanFilter(span: Span): Pick<Filter, "month" | "range"> {
  if (span === "all") return { month: undefined, range: undefined };
  if (span === "month") return { month: thisMonth(), range: undefined };
  if (span === "one") return { month: state.filter.month ?? thisMonth(), range: undefined };
  const { from, to } = state.filter.range ?? monthRange(state.filter.month ?? thisMonth());
  return { month: undefined, range: span === "own" ? { kind: span, from, to } : span === "year" ? thisYear() : lastMonths(span) };
}

export const spending = (list: Booking[]) => list.filter((b) => !b.aside && !kindOf(b.category));
export const spentOf = (list: Booking[]) => -total(spending(list)) || 0;
/** What a collection holds, and what it has cost. */
export const bookingsOf = (project: string) => state.bookings.filter((b) => b.project === project);
export const costOf = (project: string) => spentOf(bookingsOf(project));
/** Money back lowers what was spent. Income counts up, and moves count although they are no spending. */
export const spentIn = (category: string | null, r: Range, sub?: string | null) => {
  const kind = kindOf(category);
  const sum = total(bookedIn(r).filter((b) => b.category === category && (kind || !b.aside) && (kind !== "move" || b.amount < 0) && (sub === undefined || (b.sub ?? null) === sub)));
  return kind === "in" ? sum : -sum;
};
/** What each category comes to, the most first. Bookings without one count under null. */
const partsOf = (r: Range) => [...state.categories.filter((c) => !c.kind).map((c) => c.name), null].map((name) => ({ name, sum: spentIn(name, r) })).sort((a, b) => b.sum - a.sum);
/** What went to each category. */
export const spentParts = (r: Range) => partsOf(r).filter((p) => p.sum > 0);
/** The categories that got back more than was spent there, with sums below zero. */
export const backParts = (r: Range) => partsOf(r).filter((p) => p.sum < 0);
export const spentOn = (category: string | null, month: string, sub?: string | null) => spentIn(category, monthRange(month), sub);

export const isDepot = (a: Account) => a.kind === "depot";
export const positionsOf = (a: Account) => state.positions.filter((p) => p.account === a.id);
/** What still lies in a depot, without the shares that were sold. */
export const heldIn = (a: Account) => positionsOf(a).filter((p) => p.pieces);
export const depotWorth = (a: Account) => positionsOf(a).reduce((s, p) => s + p.pieces * p.price, 0);
export const coinPrice = (sign: string) => state.coins[sign]?.price ?? 0;
export const coinsWorth = (a: Account) => (a.coins ?? []).reduce((s, [sign, n]) => s + n * coinPrice(sign), 0);
export const worthOf = (a: Account) => a.balance + depotWorth(a) + coinsWorth(a);
/** A depot kept by hand has nothing but its value. */
export const isPlainDepot = (a: Account) => isDepot(a) && a.bank === null && !positionsOf(a).length;
/** Whether the user can say what an account is. Any other depot and coins are known by what lies in them. */
export const isSayable = (a: Account) => a.kind !== "krypto" && (!isDepot(a) || isPlainDepot(a));
const byKind = () => (Object.keys(SHARES) as Share[]).map((kind) => ({ kind, name: SHARES[kind][0], tint: SHARES[kind][1], sum: Math.round(active().filter((a) => shareOf(a) === kind).reduce((s, a) => s + worthOf(a), 0) * 100) / 100 }));
/** The wealth by the kind of account. An overdrawn one has no share. */
export const worthByKind = () => byKind().filter((k) => k.sum > 0);
export const overdrawnKinds = () => byKind().filter((k) => k.sum < 0);
/** A connected bank delivers its bookings itself, so nothing is entered there by hand. */
export const synced = (a: Account) => a.connected;
export const bankOf = (a: Account) => (a.connected && isMine(a) ? state.banks.find((b) => b.name === a.bank) : undefined);
/** What one of my banks brings. Somebody else can have the same bank. */
export const accountsAt = (bank: string) => active().filter((a) => isMine(a) && a.connected && a.bank === bank);
/** What a booking does to the balance of its account. Foreign money counts at the rate the balance has, so the past does not move with the rate. */
export function effect(a: Account, b: Pick<Booking, "amount" | "raw" | "currency">) {
  const rate = b.currency && a.rates?.[b.currency];
  return b.raw !== undefined && rate ? Math.round(b.raw * rate * 100) / 100 : b.amount;
}
/** Where something expected belongs. A contract goes where it was debited last, and the name decides only where nothing else is known. */
export const placeOf = (b: Pick<Expected, "name" | "category" | "sub" | "contract">): { category: string | null; sub?: string } =>
  [b.contract ? index.debits().get(b.contract) : undefined, b, index.byName().get(b.name)?.[0]].find((x) => x?.category) ?? b;

export const middle = (list: number[]): number | null => (list.length ? list.toSorted((a, b) => a - b)[Math.floor(list.length / 2)] : null);
/** What a full month usually costs in a category: the median, so one holiday does not count as normal. Nothing while no month is over. */
export const usual = (category: string) => middle(finished().map((m) => spentOn(category, m)));
/** The account the salary arrives on, or whatever comes closest to it. */
export const mainAccount = () => active().find((a) => a.id === payday().account && (everyday(a) !== undefined || isDepot(a))) ?? active().filter((a) => everyday(a) !== undefined).sort((a, b) => Number(isMine(b)) - Number(isMine(a)) || everyday(a)! - everyday(b)!)[0];
/** Where something comes from or goes to the next time: the account it was last booked on, or the main one where that is unknown or archived. */
export const homeOf = (account?: string) => (active().find((a) => a.id === account) ?? mainAccount())?.id;
/** What the main account has left until the salary. What goes off elsewhere is paid by the money there. */
export function free() {
  const main = mainAccount();
  const here = (x: { account?: string }) => homeOf(x.account) === main?.id;
  const debits = due().filter(here);
  const reserves = state.contracts.filter((c) => c.saved && here(c) && !debits.some((u) => u.contract === c.name));
  const balance = main?.balance ?? 0;
  const owed = -total(debits);
  const aside = reserves.reduce((s, c) => s + c.saved!, 0);
  const left = balance - owed - aside;
  const days = Math.max(1, daysBetween(today(), payday().day));
  const daily = -moved(spending(bookedIn(monthRange(thisMonth()))).filter((b) => !contractOf(b))) / Number(today().slice(8));
  return { from: main?.name, balance, debits, reserves, owed, aside, left, days, perDay: left / days, atPayday: left - daily * days };
}
