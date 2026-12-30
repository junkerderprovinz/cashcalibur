import { For, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { enableWheelStep } from "@glimstone/core";
import { nth, today } from "./calendar.ts";
import { drag } from "./drag.ts";
import { longDay } from "./format.ts";
import { locale, t } from "./i18n.ts";
import { still } from "./motion.ts";
import { daysIn, firstDay } from "./periods.ts";

const TALL = 44;
/** One column that rolls. The entry in the middle is the chosen one. */
function Wheel(props: { label: string; items: string[]; words?: string[]; at: number; onPick: (i: number) => void }) {
  let box!: HTMLDivElement;
  let late = 0;
  let first = true;
  const [turns, setTurns] = createSignal(0);
  const pick = (i: number) => {
    const to = Math.min(props.items.length - 1, Math.max(0, i));
    if (to !== props.at) props.onPick(to);
    setTurns((n) => n + 1);
  };
  drag(() => box, "y");
  onMount(() => onCleanup(enableWheelStep(box, (by) => pick(props.at + by))));
  // Runs after every turn, so a day that cannot be chosen rolls back to the one that counts.
  createEffect(on([() => props.at, () => props.items.length, turns], ([at]) => {
    if (Math.abs(box.scrollTop - at * TALL) > 1) box.scrollTo({ top: at * TALL, behavior: first || still() ? "instant" : "smooth" });
    first = false;
  }));
  onCleanup(() => clearTimeout(late));
  const settle = () => { clearTimeout(late); late = window.setTimeout(() => pick(Math.round(box.scrollTop / TALL)), 130); };
  const key = (e: KeyboardEvent) => {
    const by = ({ ArrowUp: -1, ArrowDown: 1, PageUp: -5, PageDown: 5, Home: -99, End: 99 } as Record<string, number>)[e.key];
    if (by) { e.preventDefault(); pick(props.at + by); }
  };
  return (
    <div ref={box} class="wheel" role="spinbutton" tabIndex={0} aria-label={props.label} aria-valuemin={1} aria-valuemax={props.items.length} aria-valuenow={props.at + 1} aria-valuetext={(props.words ?? props.items)[props.at]} onScroll={settle} onKeyDown={key}>
      <For each={props.items}>{(x, i) => <span aria-hidden="true" class={i() === props.at ? "on" : undefined} onClick={() => pick(i())}>{x}</span>}</For>
    </div>
  );
}

const MONTH_NAMES = Array.from({ length: 12 }, (_, month) => new Date(2027, month).toLocaleDateString(locale, { month: "long" }));
const SHORT_NAMES = MONTH_NAMES.map((x) => x.slice(0, 3));
const pad = (n: number) => String(n).padStart(2, "0");

/** Day, month and year side by side. Without a `first` day they begin with the first month that has bookings. A `slim` one leaves room for another beside it. */
export function DateWheels(props: { name: string; slim?: boolean; value: string; onPick: (iso: string) => void; first?: string; last: string }) {
  const first = () => props.first ?? firstDay();
  const at = () => props.value.split("-");
  const years = () => {
    const from = Number(first().slice(0, 4));
    return Array.from({ length: Number(props.last.slice(0, 4)) - from + 1 }, (_, i) => String(from + i));
  };
  const put = (year: string, month: number, day: number) => {
    const iso = `${year}-${pad(month)}-${pad(Math.min(day, daysIn(`${year}-${pad(month)}`)))}`;
    props.onPick(iso > props.last ? props.last : iso < first() ? first() : iso);
  };
  return (
    <section class="labelled">
      <h3 class="cap wheel-cap"><span>{props.name}</span><span role="status" class={props.slim ? "glim-sr-only" : undefined}>{longDay(props.value)}</span></h3>
      <div class="wheels">
        <Wheel label={t("{name}, day", { name: props.name })} items={Array.from({ length: daysIn(props.value.slice(0, 7)) }, (_, i) => nth(i + 1))} at={Number(at()[2]) - 1} onPick={(i) => put(at()[0], Number(at()[1]), i + 1)} />
        <Wheel label={t("{name}, month", { name: props.name })} items={props.slim ? SHORT_NAMES : MONTH_NAMES} words={MONTH_NAMES} at={Number(at()[1]) - 1} onPick={(i) => put(at()[0], i + 1, Number(at()[2]))} />
        <Wheel label={t("{name}, year", { name: props.name })} items={years()} at={years().indexOf(at()[0])} onPick={(i) => put(years()[i], Number(at()[1]), Number(at()[2]))} />
      </div>
    </section>
  );
}

/** A day that comes around every year, as "03-15". */
export function YearDayWheels(props: { name: string; value: string; onPick: (day: string) => void }) {
  const month = () => Number(props.value.slice(0, 2));
  const day = () => Number(props.value.slice(3));
  // Not every year has a 29th of February.
  const days = (m: number) => daysIn(`2027-${pad(m)}`);
  const put = (m: number, d: number) => props.onPick(`${pad(m)}-${pad(Math.min(d, days(m)))}`);
  return (
    <div class="wheels yearday">
      <Wheel label={t("{name}, day", { name: props.name })} items={Array.from({ length: days(month()) }, (_, i) => nth(i + 1))} at={day() - 1} onPick={(i) => put(month(), i + 1)} />
      <Wheel label={t("{name}, month", { name: props.name })} items={MONTH_NAMES} at={month() - 1} onPick={(i) => put(i + 1, day())} />
    </div>
  );
}

/** The end never lies before the beginning: the other one comes along. */
export function RangeWheels(props: { from: string; to: string; onPick: (from: string, to: string) => void; first?: string; last?: string }) {
  const last = () => props.last ?? today();
  return (
    <div class="rangewheels">
      <DateWheels slim name={t("Start")} first={props.first} last={last()} value={props.from} onPick={(d) => props.onPick(d, d > props.to ? d : props.to)} />
      <DateWheels slim name={t("End")} first={props.first} last={last()} value={props.to} onPick={(d) => props.onPick(d < props.from ? d : props.from, d)} />
    </div>
  );
}
