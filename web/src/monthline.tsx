import { For, Index, Show, createMemo, createSignal, untrack, type Accessor } from "solid-js";
import { Select } from "@glimstone/solid/Select";
import { history, thisMonth, today } from "./calendar.ts";
import type { Booking, Tint } from "./data.ts";
import { euros, monthName, monthShort, shortDay, tinyDay } from "./format.ts";
import { course } from "./flows.ts";
import { Glyph } from "./glyph.tsx";
import { tap } from "./hints.ts";
import { t } from "./i18n.ts";
import { NAMES, daysOfRange, lastMonths, monthOf, monthsOf, nameOf, ownRange, within, type Range } from "./periods.ts";
import { state } from "./state.ts";
import { close, open, range, setFocus, setMonth, setRange } from "./store.ts";
import { Action, SheetFrame, hue, saveFoot, useScrub, type MonthSteps } from "./ui.tsx";
import { RangeWheels } from "./wheels.tsx";

/** What is added up. A chosen range of your own keeps its way back to the wheels. */
export function PeriodSelect() {
  const month = () => monthOf(range());
  const own = () => range().kind === "own";
  const options = createMemo(() => [
    { value: "now", label: t("This month") },
    ...(month() && month() !== thisMonth() ? [{ value: "month", label: nameOf(range()) }] : []),
    ...(["6", "12", "24"] as const).map((k) => ({ value: k, label: NAMES[k] })),
    ...(own() ? [{ value: "own", label: t("Custom") }] : []),
    { value: "pick", label: own() ? t("Change period") : t("Custom period") },
  ].map((o) => ({ ...o, glyph: () => <Glyph name="IconCalendar" size={16} /> })));
  const pick = (v: string) => { if (v === "now") setMonth(thisMonth()); else if (v === "pick") open({ kind: "range" }); else if (v in NAMES) setRange(lastMonths(v as "6")); };
  return <Select label={t("Period")} hideLabel width="fill" options={options()} value={month() === thisMonth() ? "now" : range().kind} onChange={pick} />;
}

export function RangeWindow() {
  const [from, setFrom] = createSignal(untrack(() => range().from));
  const [to, setTo] = createSignal(untrack(() => (range().to > today() ? today() : range().to)));
  return (
    <SheetFrame title={t("Custom period")} foot={saveFoot(t("Apply"), () => { setRange(ownRange(from(), to())); close(); }, () => false, "IconCheck")}>
      <RangeWheels from={from()} to={to()} onPick={(a, b) => { setFrom(a); setTo(b); }} />
    </SheetFrame>
  );
}

/** One month back or forth, for the figure at the top. Any other stretch of time has no neighbours. */
export function monthSteps(r: Range): MonthSteps | undefined {
  const month = monthOf(r);
  if (!month) return undefined;
  const i = history().indexOf(month);
  return { name: monthName(month), back: i > 0 ? () => setMonth(history()[i - 1]) : undefined, next: month < thisMonth() ? () => setMonth(history()[i + 1]) : undefined };
}

/** The day under the finger. It goes back to the last one when other days are shown. */
export function useDay(r: Accessor<Range>) {
  const last = () => course(r(), []).length - 1;
  const [picked, setPicked] = createSignal<{ of: string; at: number }>();
  const at = () => (picked()?.of === nameOf(r()) ? Math.min(picked()!.at, last()) : last());
  return { at, last, day: () => daysOfRange(r())[at()], pick: (i: number) => setPicked({ of: nameOf(r()), at: i }) };
}

export interface Series { name: string; of: (r: Range) => number; quiet?: boolean }
/** Months as a line. The point picks one of them, the running month is dashed because it is not over. */
export function MonthLine(props: { series: Series[]; tint?: Tint; limit?: number | null; limitName?: string }) {
  let plot!: HTMLDivElement;
  const months = createMemo(() => monthsOf(range()));
  const n = () => months().length;
  const at = () => (state.focus ? months().indexOf(state.focus) : -1);
  const lines = createMemo(() => props.series.map((s) => ({ ...s, values: months().map((m) => s.of(within(range(), m))) })));
  const top = () => Math.max(1, props.limit ?? 0, ...lines().flatMap((l) => l.values)) * 1.08;
  const x = (i: number) => (n() > 1 ? (i / (n() - 1)) * 100 : 50);
  const y = (v: number) => 100 - (Math.max(0, v) / top()) * 100;
  const path = (v: number[], a: number, b: number) => v.slice(a, b + 1).map((p, i) => `${i ? "L" : "M"}${x(a + i) * 10} ${y(p) * 2}`).join("");
  const done = () => (months()[n() - 1] === thisMonth() ? n() - 2 : n() - 1);
  const near = () => (n() > 48 ? 8 : n() > 24 ? 5 : n() > 12 ? 3 : 1);
  const every = () => (n() > 48 ? 12 : n() > 24 ? 6 : 3);
  const tick = (m: string, i: number) => i === at() || n() <= 12 || ((Number(m.slice(5)) - 1) % every() === 0 && (at() < 0 || Math.abs(i - at()) >= near()));
  const pick = (i: number) => setFocus(months()[i]);
  const kind = useScrub(() => plot, n, pick);
  const said = () => (at() < 0 ? t("Whole period") : `${monthName(months()[at()])}, ${lines().map((l) => `${euros(l.values[at()])} ${l.name}`).join(", ")}`);
  return (
    <div class="stack">
      <div class={props.tint === undefined ? "monthline glim-hue" : "monthline own glim-hue-own"} style={hue(props.tint)}>
        <div ref={plot} class={kind()}>
          <svg viewBox="0 0 1000 200" preserveAspectRatio="none" aria-hidden="true">
            <Show when={lines().length === 1}><path class="area" d={`${path(lines()[0].values, 0, n() - 1)}L1000 200H0Z`} /></Show>
            <Index each={lines()}>{(l) => <g class={l().quiet ? "quiet-line" : undefined}><path class="line" d={path(l().values, 0, done())} /><Show when={done() < n() - 1}><path class="line open" d={path(l().values, done(), n() - 1)} /></Show></g>}</Index>
          </svg>
          <Show when={props.limit}>{(limit) => <Limit value={limit()} at={y(limit())} name={props.limitName} />}</Show>
          <Show when={n() <= 12}><Index each={lines()}>{(l) => <Index each={l().values}>{(v, i) => <i class={l().quiet ? "dot quiet-line" : "dot"} style={{ "inset-inline-start": `${x(i)}%`, top: `${y(v())}%` }} aria-hidden="true" />}</Index>}</Index></Show>
          <Show when={at() >= 0}><span class="cursor" style={{ "inset-inline-start": `${x(at())}%` }} aria-hidden="true"><Index each={lines()}>{(l) => <i class={l().quiet ? "quiet-line" : undefined} style={{ top: `${y(l().values[at()])}%` }} />}</Index></span></Show>
          <input type="range" min={0} max={n() - 1} value={at() < 0 ? n() - 1 : at()} aria-label={t("Month")} aria-valuetext={said()} onInput={(e) => pick(Number(e.currentTarget.value))} onClick={(e) => pick(Number(e.currentTarget.value))} />
        </div>
        <div class="ticks" aria-hidden="true"><For each={months()}>{(m, i) => <Show when={tick(m, i())}><span class={i() === at() ? "on" : undefined} style={{ "inset-inline-start": `${x(i())}%` }}>{n() > 12 && m.endsWith("-01") && i() !== at() ? m.slice(0, 4) : monthShort(m)}</span></Show>}</For></div>
      </div>
      <Show when={lines().length > 1}><p class="key glim-hue" aria-hidden="true"><Index each={lines()}>{(l) => <span><i class={l().quiet ? "in" : undefined} />{l().name}</span>}</Index></p></Show>
      <Show when={at() >= 0} fallback={<p class="from center">{t("{tap} the line to look at a month.", { tap: tap() })}</p>}><Action label={t("Whole period")} glyph="IconUndo" wide onClick={() => setFocus(null)} /></Show>
    </div>
  );
}
const Limit = (props: { value: number; at: number; name?: string }) => <span class="limitline" style={{ bottom: `${100 - props.at}%` }} aria-hidden="true"><b>{props.name ? `${props.name} ` : ""}{euros(props.value)}</b></span>;

/** The days of a month or a short stretch, adding up. The dashed line is what is usual by then. */
export function DayLine(props: { range: Range; list: Booking[]; sign?: number; at: number; onPick: (i: number) => void; usual?: number[]; tint?: Tint; limit?: number | null }) {
  let plot!: HTMLDivElement;
  const mine = createMemo(() => course(props.range, props.list, props.sign ?? -1));
  const days = createMemo(() => daysOfRange(props.range));
  const n = () => days().length;
  const top = createMemo(() => Math.max(1, props.limit ?? 0, ...mine(), ...(props.usual ?? [])) * 1.06);
  const x = (i: number) => (n() > 1 ? (i / (n() - 1)) * 1000 : 500);
  const y = (v: number) => 200 - (Math.max(0, v) / top()) * 200;
  const line = (values: number[]) => values.map((v, i) => `${i ? "L" : "M"}${x(i)} ${y(v)}`).join("");
  const last = () => mine().length - 1;
  const at = () => Math.min(props.at, last());
  const kind = useScrub(() => plot, n, (i) => props.onPick(i), last);
  const end = (d: string) => (monthOf(props.range) ? shortDay(d) : tinyDay(d));
  return (
    <div class="stack">
      <div class={props.tint === undefined ? "curve glim-hue" : "curve own glim-hue-own"} style={hue(props.tint)}>
        <div ref={plot} class={kind()}>
          <svg viewBox="0 0 1000 200" preserveAspectRatio="none" aria-hidden="true">
            <Show when={props.usual}>{(usual) => <path class="ahead" d={line(usual())} />}</Show>
            <path class="area" d={`${line(mine())}L${x(last())} 200H0Z`} />
            <path class="line" d={line(mine())} />
          </svg>
          <Show when={props.limit}>{(limit) => <Limit value={limit()} at={y(limit()) / 2} name={t("Limit")} />}</Show>
          <span class="cursor" style={{ "inset-inline-start": `${x(at()) / 10}%` }} aria-hidden="true"><i style={{ top: `${y(mine()[at()]) / 2}%` }} /></span>
          <input type="range" style={{ width: `${Math.max(2, x(last()) / 10)}%` }} min={0} max={last()} value={at()} aria-label={t("Day")} aria-valuetext={`${shortDay(days()[at()])}, ${euros(mine()[at()])}${props.usual ? `, ${t("usually {sum}", { sum: euros(props.usual[at()]) })}` : ""}`} onInput={(e) => props.onPick(Number(e.currentTarget.value))} />
        </div>
        <div class="ends" aria-hidden="true"><span>{end(days()[0])}</span><span>{end(days()[n() - 1])}</span></div>
      </div>
      <Show when={props.usual}><p class="key glim-hue" aria-hidden="true"><span><i />{nameOf(props.range)}</span><span><i class="dash" />{t("Usual")}</span></p></Show>
    </div>
  );
}
export const WEEK = [t("Mo"), t("Tu"), t("We"), t("Th"), t("Fr"), t("Sa"), t("Su")];
export const leadOf = (iso: string) => (new Date(`${iso}T12:00:00`).getDay() + 6) % 7;
