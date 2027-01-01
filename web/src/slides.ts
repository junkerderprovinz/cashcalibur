import { history, isPartial, thisMonth, today } from "./calendar.ts";
import { INCOME, total, type Booking, type Contract, type Tint } from "./data.ts";
import { euros, farMonth, monthName, shortDay } from "./format.ts";
import { byDay, changes, ordinary, savedIn, spentAll } from "./flows.ts";
import { done, inside } from "./goal-end.ts";
import { named, plural, t } from "./i18n.ts";
import { monthCount, monthRange, type Range } from "./periods.ts";
import { monthAfter } from "./rhythm.ts";
import { state } from "./state.ts";
import { active, bookedIn, bookingsIn, contractOf, costOf, inMonth, spending, spentIn, spentParts, worthOf } from "./store.ts";

/** A sum below the text, with a bar as long as its `share`. */
export interface Part { name: string; sum: number; share: number; tint?: Tint }
/** One thought of a review. `explains` names the month the assistant can say more about. */
export interface Slide { id: string; art: string; tint: Tint; over: string; big: string; text: string; bars?: Part[]; explains?: string }

const gathered = (list: Booking[]) => plural(list.length, "1 transaction has come together. Here is what became of it.", "{n} transactions have come together. Here is what became of them.");

const wealth = () => active().reduce((s, a) => s + worthOf(a), 0);
const isOver = (year: string) => year < thisMonth().slice(0, 4);
const worthIn = (month: string) => state.worth.find((w) => w.month === month)?.value;
const moved = (more: number) => t(more < 0 ? "Your net worth shrank by {sum}." : "Your net worth grew by {sum}.", { sum: euros(Math.abs(more)) });
/** How much the wealth has moved since the year began, or since its first known month. */
function grown(year: string) {
  const start = state.worth.findLast((w) => w.month < year) ?? state.worth.find((w) => w.month.startsWith(year));
  if (!start) return t("This is where your record begins.");
  const end = isOver(year) ? worthIn(`${year}-12`) : undefined;
  if (end !== undefined) return moved(end - start.value);
  const more = wealth() - start.value;
  return t(more < 0 ? "Your net worth has shrunk by {sum} since {month}." : "Your net worth has grown by {sum} since {month}.", { month: start.month < year ? t("January") : monthName(start.month), sum: euros(Math.abs(more)) });
}
/** The same for a single month. */
function grownIn(month: string) {
  const [start, end] = [worthIn(monthAfter(month, -1)), month === thisMonth() ? wealth() : worthIn(month)];
  if (start === undefined || end === undefined) return t("This is where your record begins.");
  return moved(end - start);
}

function mostly(r: Range): Slide[] {
  const [top, ...rest] = spentParts(r).flatMap(({ name, sum }) => state.categories.filter((c) => c.name === name).map((c) => ({ c, sum })));
  if (!top) return [];
  const bars = rest.length > 2 ? rest.slice(0, 3).map(({ c, sum }) => ({ name: named(c.name), sum, share: sum / top.sum, tint: c.hue })) : undefined;
  return [{ id: "wofuer", art: top.c.art ?? "geldsack", tint: top.c.hue, over: t("Most of it went on"), big: named(top.c.name), text: bars ? t("{sum}, followed by these three.", { sum: euros(top.sum) }) : `${euros(top.sum)}.`, bars }];
}
/** One visit does not make a regular. */
function haunt(spent: Booking[]): Slide[] {
  const [shop] = [...Map.groupBy(spent.filter((b) => !contractOf(b) && b.name && b.amount < 0), (b) => b.name)].sort((a, b) => b[1].length - a[1].length);
  return shop?.[1].length > 1 ? [{ id: "laden", art: "einkaufswagen", tint: 3, over: t("Your regular haunt was"), big: shop[0], text: t("You went there {n} times and left {sum} behind.", { n: shop[1].length, sum: euros(-total(shop[1])) }) }] : [];
}

/** A new year has little to tell in January, so the one before is shown. */
export function yearToShow() {
  const [year, month] = thisMonth().split("-");
  const last = String(Number(year) - 1);
  return month === "01" && state.bookings.some((b) => b.day.startsWith(last)) ? last : year;
}

export function yearSlides(year: string): Slide[] {
  const first = state.bookings.at(-1)?.day ?? today();
  const all: Range = { kind: "own", from: first > `${year}-01-01` ? first : `${year}-01-01`, to: isOver(year) ? `${year}-12-31` : today() };
  const list = bookingsIn(all);
  const spent = spending(list);
  const out = -total(spent);
  const months = history().filter((m) => m.startsWith(year) && m < thisMonth() && !isPartial(m)).map((m) => ({ m, sum: -total(spending(inMonth(m))) })).sort((a, b) => b.sum - a.sum);
  const [trip] = state.projects.filter((p) => p.from.startsWith(year)).map((p) => ({ p, sum: costOf(p.id) })).sort((a, b) => b.sum - a.sum);
  const saved = Math.max(0, savedIn(list));
  const income = total(list.filter((b) => b.category === INCOME));
  const goal = state.goals.filter((g) => !done(g)).sort((a, b) => inside(b) / b.target - inside(a) / a.target)[0];
  const [most, least] = [months[0], months.at(-1)];
  return [
    { id: "auf", art: "p-feuerwerk", tint: 6, over: t("Your year"), big: year, text: gathered(list) },
    { id: "aus", art: "geldbeutel", tint: 1, over: t("You spent"), big: euros(out), text: t("You took in {income}. On average, {sum} went out each month.", { income: euros(income), sum: euros(out / Math.max(1, monthCount(all))) }) },
    ...mostly(all),
    ...haunt(spent),
    ...(months.length > 1 ? [{ id: "monate", art: "z-kalender", tint: 5, over: t("Your most expensive month was"), big: monthName(most.m), text: t("{most} went out. You were at your thriftiest in {month}, with {least}.", { most: euros(most.sum), month: monthName(least!.m), least: euros(least!.sum) }) }] : []),
    ...(trip?.sum > 0 ? [{ id: "reise", art: trip.p.art, tint: 4, over: t("This must have been lovely too"), big: trip.p.name, text: t("All in all, it cost {sum}.", { sum: euros(trip.sum) }) }] : []),
    { id: "sparen", art: "sparen", tint: 0, over: t("You set aside"), big: euros(saved), text: grown(year) },
    { id: "neu", art: "p-sekt", tint: 2, over: t("Here's to a good"), big: String(Number(year) + 1), text: goal ? t(goal.joint ? "Together you're only {sum} away from {goal}." : "You're only {sum} away from {goal}.", { goal: goal.name, sum: euros(goal.target - inside(goal)) }) : t("Perhaps with a first savings goal?") },
  ];
}

const COVERS = ["z-schneeflocke", "s-schlittschuh", "g-blumen", "versicherung", "t-schmetterling", "e-erdbeere", "e-eis", "strand", "e-apfel", "t-igel", "p-laterne", "p-weihnachtsbaum"];
/** A picture that fits the time of year. */
export const coverOf = (month: string) => COVERS[Number(month.slice(5, 7)) - 1];

/** For this many days a new month has little to tell, so the one before is shown. */
const LOOK_BACK = 7;
export function monthToShow() {
  const last = monthAfter(thisMonth(), -1);
  return Number(today().slice(8)) <= LOOK_BACK && inMonth(last).length ? last : thisMonth();
}

function compared(month: string) {
  const usual = ordinary(month);
  if (!usual.length) return "";
  const now = month === thisMonth();
  const more = spentAll(monthRange(month)) - (now ? usual[Number(today().slice(8)) - 1] : usual.at(-1)!);
  const sum = euros(Math.abs(more));
  if (Math.abs(more) < 10) return t("That's about what you usually spend.");
  if (now) return t(more > 0 ? "That's {sum} more than you usually spend by this day." : "That's {sum} less than you usually spend by this day.", { sum });
  return t(more > 0 ? "That's {sum} more than usual." : "That's {sum} less than usual.", { sum });
}
/** The category furthest from what it usually costs, other than the one named already. */
function unusual(month: string, but?: string): Slide[] {
  const range = monthRange(month);
  const change = changes(range).find((c) => c.name !== but);
  const category = state.categories.find((c) => c.name === change?.name);
  if (!change || !category) return [];
  const more = change.more > 0;
  const values = { sum: euros(spentIn(change.name, range)), more: euros(Math.abs(change.more)) };
  return [{ id: "anders", art: category.art ?? "geldsack", tint: category.hue, over: t(more ? "More than usual went on" : "Less than usual went on"), big: named(category.name), text: t(more ? "{sum} this time, {more} more than usual." : "{sum} this time, {more} less than usual.", values) }];
}
function dearestDay(month: string): Slide[] {
  const days = byDay(monthRange(month)).filter((d) => d.sum > 0).sort((a, b) => b.sum - a.sum);
  if (days.length < 2) return [];
  const [{ day, sum, list }] = days;
  const most = list.reduce((a, b) => (b.amount < a.amount ? b : a));
  const values = { sum: euros(sum), most: euros(-most.amount), name: most.name };
  return [{ id: "tag", art: "z-kalender", tint: 5, over: t("Your most expensive day was"), big: shortDay(day), text: !most.name ? t("{sum} went out that day.", values) : list.length > 1 ? t("{sum} went out that day, {most} of it at {name}.", values) : t("{sum} went out that day, all of it at {name}.", values) }];
}
const monthsBetween = (a: string, b: string) => (Number(b.slice(0, 4)) - Number(a.slice(0, 4))) * 12 + Number(b.slice(5, 7)) - Number(a.slice(5, 7));
const isDue = (c: Contract, month: string) => !!c.next && month >= c.from && (!c.until || month <= c.until) && monthsBetween(c.next, month) % (c.every ?? 1) === 0;
/** The contracts of the month after, unless that one is over as well. */
function ahead(month: string): Slide[] {
  const next = monthAfter(month);
  const due = next < thisMonth() ? [] : state.contracts.filter((c) => isDue(c, next)).sort((a, b) => b.amount - a.amount);
  if (!due.length) return [];
  const bars = due.slice(0, 3).map((c) => ({ name: c.name, sum: c.amount, share: c.amount / due[0].amount, tint: state.categories.find((x) => x.name === c.category)?.hue }));
  const text = due.length > 3 ? t("{n} contracts are due. These three cost the most.", { n: due.length }) : plural(due.length, "1 contract is due.", "{n} contracts are due.");
  return [{ id: "kommt", art: "z-rechnung", tint: 2, over: t("Contracts in {month}", { month: farMonth(next) }), big: euros(due.reduce((s, c) => s + c.amount, 0)), text, bars }];
}

export function monthSlides(month: string): Slide[] {
  const range = monthRange(month);
  const list = bookedIn(range);
  const top = mostly(range);
  const income = t("You took in {income}.", { income: euros(total(list.filter((b) => b.category === INCOME))) });
  return [
    { id: "auf", art: coverOf(month), tint: 6, over: t("Your month"), big: monthName(month), text: gathered(list) },
    { id: "aus", art: "geldbeutel", tint: 1, over: t("You spent"), big: euros(spentAll(range)), text: `${compared(month)} ${income}`.trim(), explains: state.ki.on && state.ki.review ? month : undefined },
    ...top,
    ...unusual(month, spentParts(range)[0]?.name ?? undefined),
    ...dearestDay(month),
    ...haunt(spending(list)),
    { id: "sparen", art: "sparen", tint: 0, over: t("You set aside"), big: euros(Math.max(0, savedIn(list))), text: grownIn(month) },
    ...ahead(month),
  ];
}
