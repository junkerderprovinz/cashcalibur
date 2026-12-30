import { For, Index, Show, createMemo, createSignal, onCleanup, onMount, untrack, type JSX } from "solid-js";
import { history, isPartial, thisMonth, today } from "./calendar.ts";
import { INCOME, total, type Tint } from "./data.ts";
import { drag } from "./drag.ts";
import { euros, monthName } from "./format.ts";
import { savedIn } from "./flows.ts";
import { Glad } from "./glad.tsx";
import { Glyph } from "./glyph.tsx";
import { done, inside } from "./goal-end.ts";
import { named, plural, t } from "./i18n.ts";
import { still } from "./motion.ts";
import { monthCount, type Range } from "./periods.ts";
import { ownFigure } from "./persons.ts";
import { costOf } from "./projects.tsx";
import { state } from "./state.ts";
import { active, bookingsIn, contractOf, inMonth, spending, spentParts, worthOf } from "./store.ts";
import { Bar, Picture, go, hue } from "./ui.tsx";

interface Slide { id: string; art: string; tint: Tint; over: string; big: string; text: string; more?: () => JSX.Element }

/** How much the wealth has moved since the year began, or since its first known month. */
function grown(year: string) {
  const start = state.worth.findLast((w) => w.month < year) ?? state.worth.find((w) => w.month.startsWith(year));
  if (!start) return t("This is where your record begins.");
  const more = active().reduce((s, a) => s + worthOf(a), 0) - start.value;
  return t(more < 0 ? "Your net worth has shrunk by {sum} since {month}." : "Your net worth has grown by {sum} since {month}.", { month: start.month < year ? t("January") : monthName(start.month), sum: euros(Math.abs(more)) });
}

export function slides(year: string): Slide[] {
  const first = state.bookings.at(-1)?.day ?? today();
  const all: Range = { kind: "own", from: first > `${year}-01-01` ? first : `${year}-01-01`, to: today() };
  const list = bookingsIn(all);
  const spent = spending(list);
  const out = -total(spent);
  const months = history().filter((m) => m.startsWith(year) && m < thisMonth() && !isPartial(m)).map((m) => ({ m, sum: -total(spending(inMonth(m))) })).sort((a, b) => b.sum - a.sum);
  const cats = spentParts(all).flatMap(({ name, sum }) => state.categories.filter((c) => c.name === name).map((c) => ({ c, sum })));
  const shops = [...Map.groupBy(spent.filter((b) => !contractOf(b) && b.name && b.amount < 0), (b) => b.name)].sort((a, b) => b[1].length - a[1].length);
  const trips = state.projects.filter((p) => p.from.startsWith(year)).map((p) => ({ p, sum: costOf(p.id) })).sort((a, b) => b.sum - a.sum);
  const saved = Math.max(0, savedIn(list));
  const income = total(list.filter((b) => b.category === INCOME));
  const goal = state.goals.filter((g) => !done(g)).sort((a, b) => inside(b) / b.target - inside(a) / a.target)[0];
  const [top, ...rest] = cats;
  // One visit does not make a regular.
  const shop = shops[0]?.[1].length > 1 ? shops[0] : undefined;
  const [trip] = trips;
  const [most, least] = [months[0], months.at(-1)];
  return [
    { id: "auf", art: "p-feuerwerk", tint: 6, over: t("Your year"), big: year, text: plural(list.length, "1 transaction has come together. Here is what became of it.", "{n} transactions have come together. Here is what became of them.") },
    { id: "aus", art: "geldbeutel", tint: 1, over: t("You spent"), big: euros(out), text: t("You took in {income}. On average, {sum} went out each month.", { income: euros(income), sum: euros(out / Math.max(1, monthCount(all))) }) },
    ...(top ? [{ id: "wofuer", art: top.c.art ?? "geldsack", tint: top.c.hue, over: t("Most of it went on"), big: named(top.c.name), text: rest.length > 2 ? t("{sum}, followed by these three.", { sum: euros(top.sum) }) : `${euros(top.sum)}.`, more: () => <div class="slide-bars"><For each={rest.slice(0, 3)}>{({ c, sum }) => <span><span>{named(c.name)}</span><b class="glim-num">{euros(sum)}</b><Bar share={sum / top.sum} tint={c.hue} /></span>}</For></div> }] : []),
    ...(shop ? [{ id: "laden", art: "einkaufswagen", tint: 3, over: t("Your regular haunt was"), big: shop[0], text: t("You went there {n} times and left {sum} behind.", { n: shop[1].length, sum: euros(-total(shop[1])) }) }] : []),
    ...(months.length > 1 ? [{ id: "monate", art: "z-kalender", tint: 5, over: t("Your most expensive month was"), big: monthName(most.m), text: t("{most} went out. You were at your thriftiest in {month}, with {least}.", { most: euros(most.sum), month: monthName(least!.m), least: euros(least!.sum) }) }] : []),
    ...(trip?.sum > 0 ? [{ id: "reise", art: trip.p.art, tint: 4, over: t("This must have been lovely too"), big: trip.p.name, text: t("All in all, it cost {sum}.", { sum: euros(trip.sum) }) }] : []),
    { id: "sparen", art: "sparen", tint: 0, over: t("You set aside"), big: euros(saved), text: grown(year) },
    { id: "neu", art: "p-sekt", tint: 2, over: t("Here's to a good"), big: String(Number(year) + 1), text: goal ? t(goal.joint ? "Together you are only {sum} away from {goal}." : "You are only {sum} away from {goal}.", { goal: goal.name, sum: euros(goal.target - inside(goal)) }) : t("Perhaps with a first savings goal?") },
  ];
}

/** The year as pictures to swipe through, one thought on each. */
export function YearReview() {
  let strip!: HTMLDivElement;
  const year = untrack(thisMonth).slice(0, 4);
  const list = createMemo(() => slides(year));
  const [at, setAt] = createSignal(0);
  drag(() => strip, "x");
  onMount(() => {
    const key = (e: KeyboardEvent) => { const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (by) strip.scrollBy({ left: by * strip.clientWidth, behavior: "instant" }); };
    addEventListener("keydown", key);
    onCleanup(() => removeEventListener("keydown", key));
  });
  const to = (i: number) => strip.scrollTo({ left: Math.max(0, Math.min(list().length - 1, i)) * strip.clientWidth, behavior: still() ? "instant" : "smooth" });
  const last = () => at() === list().length - 1;
  return (
    <div class="review">
      <div class="review-dots" role="group" aria-label={t("Pages")}><Index each={list()}>{(_, i) => <button type="button" aria-label={t("Page {n} of {count}", { n: i + 1, count: list().length })} aria-current={i === at() ? "step" : undefined} data-done={i <= at() ? "" : undefined} onClick={() => to(i)} />}</Index></div>
      <div ref={strip} class="review-strip" role="group" aria-label={t("Your year {year}", { year })} onScroll={() => setAt(Math.round(strip.scrollLeft / Math.max(1, strip.clientWidth)))}>
        <Index each={list()}>
          {(s, i) => (
            <section class="slide glim-hue-own" style={hue(s().tint)} data-on={i === at() ? "" : undefined} aria-hidden={i !== at()}>
              <span class="slide-art"><Show when={i === 0 && ownFigure()} fallback={<Picture art={s().art} letter={s().big} />}>{(me) => <Glad me={me()} art={s().art} leaps />}</Show></span>
              <p class="slide-over">{s().over}</p>
              <p class={s().big.length > 14 ? "slide-big long" : "slide-big"}>{s().big}</p>
              <p class="slide-text">{s().text}</p>
              {s().more?.()}
            </section>
          )}
        </Index>
      </div>
      <div class="review-foot">
        <button type="button" class="btn" disabled={at() === 0} onClick={() => to(at() - 1)}><Glyph name="IconBack" size={16} /><span class="lb">{t("Back")}</span></button>
        <button type="button" class="btn main" onClick={() => (last() ? go("uebersicht") : to(at() + 1))}><Glyph name={last() ? "IconCheck" : "IconForward"} size={16} /><span class="lb">{last() ? t("Done") : t("Continue")}</span></button>
      </div>
    </div>
  );
}
