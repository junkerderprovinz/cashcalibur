import { For, Index, Show, createMemo, createSignal, onCleanup, onMount, untrack, type JSX } from "solid-js";
import { history, isPartial, thisMonth, today } from "./calendar.ts";
import { INCOME, total, type Tint } from "./data.ts";
import { drag } from "./drag.ts";
import { euros, monthName } from "./format.ts";
import { savedIn } from "./flows.ts";
import { Glad } from "./glad.tsx";
import { Glyph } from "./glyph.tsx";
import { done, inside } from "./goal-end.ts";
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
  if (!start) return "Hier beginnt die Aufzeichnung.";
  const more = active().reduce((s, a) => s + worthOf(a), 0) - start.value;
  return `Dein Vermögen ist seit ${start.month < year ? "Januar" : monthName(start.month)} um ${euros(Math.abs(more))} ${more < 0 ? "geschrumpft" : "gewachsen"}.`;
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
    { id: "auf", art: "p-feuerwerk", tint: 6, over: "Dein Jahr", big: year, text: `${list.length === 1 ? "1 Buchung hat" : `${list.length.toLocaleString("de-DE")} Buchungen haben`} sich angesammelt. Das ist daraus geworden.` },
    { id: "aus", art: "geldbeutel", tint: 1, over: "Ausgegeben hast du", big: euros(out), text: `Eingenommen hast du ${euros(income)}. Im Schnitt gingen ${euros(out / Math.max(1, monthCount(all)))} im Monat weg.` },
    ...(top ? [{ id: "wofuer", art: top.c.art ?? "geldsack", tint: top.c.hue, over: "Am meisten ging für", big: top.c.name, text: rest.length > 2 ? `${euros(top.sum)}, danach kamen diese drei.` : `${euros(top.sum)}.`, more: () => <div class="slide-bars"><For each={rest.slice(0, 3)}>{({ c, sum }) => <span><span>{c.name}</span><b class="glim-num">{euros(sum)}</b><Bar share={sum / top.sum} tint={c.hue} /></span>}</For></div> }] : []),
    ...(shop ? [{ id: "laden", art: "einkaufswagen", tint: 3, over: "Dein Stammladen war", big: shop[0], text: `${shop[1].length} Mal warst du dort und hast ${euros(-total(shop[1]))} gelassen.` }] : []),
    ...(months.length > 1 ? [{ id: "monate", art: "z-kalender", tint: 5, over: "Dein teuerster Monat war der", big: monthName(most.m), text: `${euros(most.sum)} gingen weg. Am sparsamsten warst du im ${monthName(least!.m)}, da waren es ${euros(least!.sum)}.` }] : []),
    ...(trip?.sum > 0 ? [{ id: "reise", art: trip.p.art, tint: 4, over: "Schön war bestimmt auch", big: trip.p.name, text: `Alles zusammen hat das ${euros(trip.sum)} gekostet.` }] : []),
    { id: "sparen", art: "sparen", tint: 0, over: "Zurückgelegt hast du", big: euros(saved), text: grown(year) },
    { id: "neu", art: "p-sekt", tint: 2, over: "Auf ein gutes", big: String(Number(year) + 1), text: goal ? `Für ${goal.name} fehlen ${goal.joint ? "euch" : "dir"} nur noch ${euros(goal.target - inside(goal))}.` : "Vielleicht mit einem ersten Sparziel?" },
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
      <div class="review-dots" role="group" aria-label="Seiten"><Index each={list()}>{(_, i) => <button type="button" aria-label={`Seite ${i + 1} von ${list().length}`} aria-current={i === at() ? "step" : undefined} data-done={i <= at() ? "" : undefined} onClick={() => to(i)} />}</Index></div>
      <div ref={strip} class="review-strip" role="group" aria-label={`Dein Jahr ${year}`} onScroll={() => setAt(Math.round(strip.scrollLeft / Math.max(1, strip.clientWidth)))}>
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
        <button type="button" class="btn" disabled={at() === 0} onClick={() => to(at() - 1)}><Glyph name="IconBack" size={16} /><span class="lb">Zurück</span></button>
        <button type="button" class="btn main" onClick={() => (last() ? go("uebersicht") : to(at() + 1))}><Glyph name={last() ? "IconCheck" : "IconForward"} size={16} /><span class="lb">{last() ? "Fertig" : "Weiter"}</span></button>
      </div>
    </div>
  );
}
