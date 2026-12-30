import { For, Show, createMemo, createSignal, untrack } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { finished, isPartial, nth, today } from "./calendar.ts";
import type { Tint } from "./data.ts";
import { currencySign, euros, longDay, money, monthName, monthShort, shortDay } from "./format.ts";
import { byDay, changes, course, flowOf, ordinary, spentAll } from "./flows.ts";
import { tap } from "./hints.ts";
import { filled, named, t } from "./i18n.ts";
import { DayLine, MonthLine, WEEK, leadOf, monthSteps, useDay } from "./monthline.tsx";
import { isLong, monthCount, monthOf, monthsOf, nameOf, running, when, within, type Range } from "./periods.ts";
import { state } from "./state.ts";
import { bookingsIn, filterOf, payday, range, setFocus, setRange, showBookings, shownRange, spending } from "./store.ts";
import { BookingRow, CategoryTile, Hero, Tile, go, hue } from "./ui.tsx";

const FIXED = 6;
const DAILY = 1;
const SAVED = 7;
/** The page of a category adds up the chosen days, so these become the chosen ones where they differ. */
export function toCategory(name: string | null, r: Range) {
  if (!name) return showBookings({ category: "Ohne Kategorie", ...filterOf(r) });
  const shown = shownRange();
  if (r.from !== shown.from || r.to !== shown.to) setRange(r);
  go(`auswertung/${encodeURIComponent(name)}`);
}

interface Stream { name: string; sum: number; tint?: Tint; category?: string | null; picture?: string; glyph?: string; run?: () => void }
const TALL = 260;
/** The income on the left, everything it went to on the right. Each band is as thick as its amount. */
function MoneyFlow(props: { range: Range }) {
  const [all, setAll] = createSignal(false);
  const f = createMemo(() => flowOf(props.range));
  const whole = () => f().income + f().back + f().own;
  const pay = () => { const p = payday(); return p.amount > 0 && props.range.to >= p.day ? p : undefined; };
  const drawn = createMemo(() => {
    const { spent, saved, left } = f();
    const { range } = props;
    const save = state.categories.find((c) => c.kind === "save");
    const shown = all() || spent.length <= 6 ? spent : spent.slice(0, 5);
    const rest = spent.slice(shown.length);
    const streams: Stream[] = [
      ...shown.map((p) => ({ name: named(p.name ?? "Ohne Kategorie"), sum: p.sum, tint: state.categories.find((c) => c.name === p.name)?.hue, category: p.name, run: () => toCategory(p.name, range) })),
      ...(rest.length ? [{ name: t("{n} more", { n: rest.length }), sum: rest.reduce((s, p) => s + p.sum, 0), glyph: "IconViewList", run: () => { setAll(true); } }] : []),
      ...(saved > 0 ? [{ name: t("Set aside"), sum: saved, tint: save?.hue ?? SAVED, picture: "sparen", run: save && (() => toCategory(save.name, range)) }] : []),
      ...(left > 0 ? [{ name: t("Left over"), sum: left, picture: "geldbeutel" }] : []),
    ];
    const thick = (n: number) => Math.max(3, (n / whole()) * TALL);
    const slots = streams.map((s) => Math.max(52, thick(s.sum) + 10));
    const height = slots.reduce((a, b) => a + b, 0);
    const trunk = streams.reduce((s, x) => s + thick(x.sum), 0);
    let from = (height - trunk) / 2;
    let slot = 0;
    const bands = streams.map((s, i) => {
      const h = thick(s.sum);
      const a = from;
      const b = slot + (slots[i] - h) / 2;
      from += h;
      slot += slots[i];
      return { ...s, h, a, b, tall: slots[i] };
    });
    return { bands, height, trunk, own: (f().own / whole()) * trunk };
  });
  const sum = (n: number) => <b class="glim-num">{euros(n)}</b>;
  const origin = () => {
    const { back, own } = f();
    const p = pay();
    const income = p ? filled("{amount} of income, with your salary on the {day}", { amount: sum(f().income), day: nth(Number(p.day.slice(8))) }) : filled("{amount} of income", { amount: sum(f().income) });
    if (back > 0 && own > 0) return filled("{income}, another {back} in refunds and {own} from savings", { income, back: sum(back), own: sum(own) });
    if (back > 0) return filled("{income}, and another {back} in refunds", { income, back: sum(back) });
    return own > 0 ? filled("{income}, and another {own} from savings", { income, own: sum(own) }) : income;
  };
  return (
    <Show when={whole() > 0} fallback={<EmptyState nested art="empty" title={t("There was nothing in this period.")} />}>
      <p class="flow-head">{origin()}</p>
      <div class="flow" style={{ height: `${drawn().height}px` }}>
        <span class="flow-in" style={{ top: `${(drawn().height - drawn().trunk) / 2}px`, height: `${drawn().trunk}px` }} aria-hidden="true"><i style={{ height: `${drawn().trunk - drawn().own}px` }} /><Show when={drawn().own > 0}><i class="own" /></Show></span>
        <svg viewBox={`0 0 100 ${drawn().height}`} preserveAspectRatio="none" aria-hidden="true">
          <For each={drawn().bands}>{(b) => <path class={b.tint === undefined ? undefined : "glim-hue-own"} style={{ ...hue(b.tint), "stroke-width": b.h > 10 ? 2 : 0 }} d={`M0 ${b.a}C50 ${b.a} 50 ${b.b} 100 ${b.b}V${b.b + b.h}C50 ${b.b + b.h} 50 ${b.a + b.h} 0 ${b.a + b.h}Z`} />}</For>
        </svg>
        <div class="flow-out">
          <For each={drawn().bands}>
            {(b) => {
              const inner = (
                <>
                  <i class={b.tint === undefined ? undefined : "glim-hue-own"} style={{ ...hue(b.tint), height: `${b.h}px` }} aria-hidden="true" />
                  {b.glyph ? <Tile glyph={b.glyph} /> : b.picture ? <Tile art={b.picture} /> : <CategoryTile name={b.category ?? null} />}
                  <span class="tx"><span class="nm">{b.name}</span><span class="sb glim-num">{euros(b.sum)}</span></span>
                </>
              );
              const style = { height: `${b.tall}px` };
              return b.run ? <button type="button" style={style} onClick={b.run}>{inner}</button> : <div style={style}>{inner}</div>;
            }}
          </For>
        </div>
      </div>
    </Show>
  );
}

function Hundred(props: { range: Range }) {
  const f = createMemo(() => flowOf(props.range));
  const list = () => ([[t("Contracts"), f().fixed, FIXED], [t("Everything else"), f().out - f().fixed, DAILY], [t("Set aside"), f().saved, SAVED], [t("Left over|of a hundred"), Math.max(0, f().left), undefined]] as [string, number, number | undefined][]).filter(([, sum]) => sum > 0);
  const whole = () => list().reduce((s, [, sum]) => s + sum, 0);
  return (
    <Show when={whole() > 0}>
      <Card title={t("Out of 100 {currency}", { currency: currencySign() })} hint={f().left < 0 ? t("Based on everything you spent. That was more than your income.") : t(f().own > 0 ? "How every 100 {currency} from income and savings is split." : "How every 100 {currency} of your income is split.", { currency: currencySign() })} hueIndex={1}>
        <div class="split" aria-hidden="true"><For each={list()}>{([, sum, tint]) => <i class={tint === undefined ? undefined : "glim-hue-own"} style={{ ...hue(tint), "flex-grow": sum }} />}</For></div>
        <dl class="legend"><For each={list()}>{([name, sum, tint]) => <div><dt><i class={tint === undefined ? undefined : "glim-hue-own"} style={hue(tint)} aria-hidden="true" />{name}</dt><dd class="glim-num">{euros((sum / whole()) * 100)}</dd></div>}</For></dl>
      </Card>
    </Show>
  );
}

export function FlowTop() {
  const shown = createMemo(shownRange);
  const f = createMemo(() => flowOf(shown()));
  return (
    <div class="stack">
      <Hero label={t(f().left < 0 ? "Overspent {when}" : running(shown()) ? "Probably left over {when}" : "Left over {when}", { when: when(shown()) })} value={Math.abs(f().left)} format={money} months={monthSteps(range())}>
        <span class="hero-line">{f().saved > 0 ? t("and {amount} set aside", { amount: euros(f().saved) }) : t("nothing set aside")}</span>
      </Hero>
      <Show when={isLong(range())}><MonthLine series={[{ name: t("Income|all of it"), of: (r) => flowOf(r).income, quiet: true }, { name: t("Spending"), of: (r) => flowOf(r).out }]} /></Show>
    </div>
  );
}
export function FlowCards() {
  return (
    <>
      <Card title={t("Where your money goes")} hint={shownRange().to > today() ? t("What is still to come in {month} is already counted.", { month: monthName(today().slice(0, 7)) }) : undefined} hueIndex={0}><Show when={nameOf(shownRange())} keyed>{(_) => <MoneyFlow range={shownRange()} />}</Show></Card>
      <Hundred range={shownRange()} />
    </>
  );
}

const against = (r: Range) => (r.kind === "12" ? t("Compared with the year before, per month.") : r.kind === "6" ? t("Compared with the 6 months before, per month.") : t("Compared with the time before, per month."));
function Changes(props: { range: Range }) {
  const list = createMemo(() => changes(props.range).slice(0, 6));
  const top = () => Math.max(...list().map((c) => Math.abs(c.more)));
  const month = () => monthOf(props.range);
  const hint = () => (!month() ? against(props.range) : running(props.range) ? t("Compared with what you usually spend by the {day}.", { day: nth(Number(today().slice(8))) }) : t("Compared with an ordinary month."));
  return (
    <Show when={list().length || (month() && finished().length)}>
      <Card title={month() ? t("More or less than usual") : t("More or less than before")} hint={hint()} hueIndex={2}>
        <Show when={list().length} fallback={<EmptyState nested art="empty" title={t("Everything as usual.")} />}>
          <div class="rows">
            <For each={list()}>
              {(c) => (
                <button type="button" class="row change" onClick={() => toCategory(c.name, props.range)}>
                  <CategoryTile name={c.name} />
                  <span class="tx">
                    <span class="change-text"><span class="nm">{named(c.name)}</span><span class="glim-num">{t(c.more > 0 ? "{amount} more" : "{amount} less", { amount: euros(Math.abs(c.more)) })}</span></span>
                    <span class={c.more > 0 ? "diverge more" : "diverge"} aria-hidden="true"><i style={{ width: `${(Math.abs(c.more) / top()) * 50}%` }} /></span>
                  </span>
                </button>
              )}
            </For>
          </div>
        </Show>
      </Card>
    </Show>
  );
}

const level = (sum: number, top: number) => (sum <= 0 ? 0 : Math.min(4, 1 + Math.floor((sum / top) ** 0.8 * 3.999)));
function Days(props: { range: Range }) {
  const days = createMemo(() => byDay(props.range));
  const top = () => Math.max(1, ...days().map((d) => d.sum));
  const [at, setAt] = createSignal(untrack(() => days().findIndex((d) => d.sum === top())));
  return (
    <Card title={t("Your days")} hint={t("The stronger the colour, the more you spent that day. Contracts don't count here.")} hueIndex={3}>
      <div class="days glim-hue" role="group" aria-label={t("Days {when}", { when: when(props.range) })}>
        <For each={WEEK}>{(w) => <span aria-hidden="true">{w}</span>}</For>
        <For each={days()}>{(d, i) => <button type="button" data-level={level(d.sum, top())} style={{ "grid-column-start": i() ? undefined : leadOf(props.range.from) + 1 }} aria-pressed={i() === at()} disabled={d.day > today()} aria-label={`${shortDay(d.day)}, ${euros(d.sum)}`} onClick={() => setAt(i())}>{Number(d.day.slice(8))}</button>}</For>
      </div>
      <Show when={days()[at()]}>
        {(here) => (
          <>
            <p class="day-head"><span>{longDay(here().day)}</span><b class="glim-num">{money(here().sum)}</b></p>
            <Show when={here().list.length} fallback={<p class="quiet">{t("You spent nothing that day.")}</p>}><div class="rows"><For each={here().list}>{(b) => <BookingRow b={b} />}</For></div></Show>
          </>
        )}
      </Show>
    </Card>
  );
}
/** The same for a long stretch. A month leads to its days. */
function Months(props: { range: Range }) {
  const list = createMemo(() => monthsOf(props.range).map((m) => ({ m, sum: spentAll(within(props.range, m)) })));
  const top = () => Math.max(1, ...list().map((x) => x.sum));
  const low = () => Math.min(...list().map((x) => x.sum));
  const shade = (sum: number) => 1 + Math.min(3, Math.floor(((sum - low()) / Math.max(1, top() - low())) * 3.999));
  return (
    <Card title={t("Your months")} hint={t("The stronger the colour, the more you spent. {tap} a month to see its days.", { tap: tap() })} hueIndex={3}>
      <For each={[...new Set(list().map((x) => x.m.slice(0, 4)))]}>
        {(y) => (
          <section class="labelled years">
            <h3 class="cap">{y}</h3>
            <div class="days monthgrid glim-hue"><For each={list().filter((x) => x.m.startsWith(y))}>{(x) => <button type="button" data-level={shade(x.sum)} aria-label={`${monthName(x.m)}, ${euros(x.sum)}`} onClick={() => setFocus(x.m)}>{monthShort(x.m)}<small class="glim-num">{euros(x.sum)}</small></button>}</For></div>
          </section>
        )}
      </For>
    </Card>
  );
}

export const CourseTop = () => <Show when={isLong(range())} fallback={<CourseDays range={range()} />}><CourseLong range={range()} /></Show>;
export function CourseCards() {
  const long = () => isLong(range()) && !state.focus;
  return <><Changes range={shownRange()} /><Show when={long()} fallback={<Show when={nameOf(shownRange())} keyed>{(_) => <Days range={shownRange()} />}</Show>}><Months range={range()} /></Show></>;
}
function CourseDays(props: { range: Range }) {
  const mine = createMemo(() => course(props.range));
  const { at, last, day, pick } = useDay(() => props.range);
  const usual = createMemo(() => { const month = monthOf(props.range); const days = month ? ordinary(month) : []; return days.length ? days : undefined; });
  const whole = () => at() === last() && !running(props.range);
  const line = () => {
    const often = usual();
    if (!often) return t("{amount} a day", { amount: euros(mine()[at()] / (at() + 1)) });
    const less = often[at()] - mine()[at()];
    if (Math.abs(less) < 1) return t("as much as usual");
    const amount = euros(Math.abs(less));
    if (whole()) return t(less > 0 ? "{amount} less than in a usual month" : "{amount} more than in a usual month", { amount });
    return t(less > 0 ? "{amount} less than usual by then" : "{amount} more than usual by then", { amount });
  };
  return (
    <div class="stack">
      <Hero label={whole() ? t("Spent {when}", { when: when(props.range) }) : t("Spent up to {day}", { day: shortDay(day()) })} value={mine()[at()]} format={money} months={monthSteps(props.range)}>
        <span class="hero-line">{line()}</span>
      </Hero>
      <DayLine range={props.range} list={spending(bookingsIn(props.range))} at={at()} onPick={pick} usual={usual()} />
    </div>
  );
}
function CourseLong(props: { range: Range }) {
  const shown = createMemo(shownRange);
  const average = createMemo(() => spentAll(props.range) / monthCount(props.range));
  const full = createMemo(() => spentAll(shown()));
  const sums = createMemo(() => monthsOf(props.range).map((m) => ({ m, r: within(props.range, m) })).filter(({ m, r }) => r.kind === "month" && !running(r) && !isPartial(m)).map(({ m, r }) => ({ m, sum: spentAll(r) })).sort((a, b) => b.sum - a.sum));
  const line = () => {
    if (state.focus) return t(full() > average() ? "{amount} more than average" : "{amount} less than average", { amount: euros(Math.abs(full() - average())) });
    return sums().length > 1 ? t("Most in {most}, least in {least}", { most: monthName(sums()[0].m), least: monthName(sums().at(-1)!.m) }) : nameOf(props.range);
  };
  return (
    <div class="stack">
      <Hero label={state.focus ? t("Spent {when}", { when: when(shown()) }) : t("Monthly average, {range}", { range: nameOf(props.range) })} value={state.focus ? full() : average()} format={money}>
        <span class="hero-line">{line()}</span>
      </Hero>
      <MonthLine series={[{ name: t("Spending"), of: spentAll }]} limit={average()} limitName={t("Average")} />
    </div>
  );
}
