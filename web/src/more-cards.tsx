import { For, Show, createMemo, type JSX } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { thisMonth, today } from "./calendar.ts";
import { deadlines } from "./cancel.tsx";
import { toCategory } from "./charts.tsx";
import { ordinary, spentAll } from "./flows.ts";
import { daysBetween, euros, farDay, farMonth, money, monthName, relativeDay } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { inside, ownTarget } from "./goal-end.ts";
import { named, plural, t } from "./i18n.ts";
import { LoanRow } from "./loan-pages.tsx";
import { debts } from "./loans.ts";
import { bestDepot, nextPayout, paid } from "./payouts.ts";
import { monthRange, type Range } from "./periods.ts";
import { PotCard } from "./pot.tsx";
import { ProjectRow } from "./projects.tsx";
import { coverOf, monthToShow, yearToShow } from "./slides.ts";
import { state, type CardId } from "./state.ts";
import { lastDebit, open, setRange, showBookings, spentParts } from "./store.ts";
import { Action, Bar, BookingRow, CategoryTile, PicRing, Picture, Rolling, Row, go } from "./ui.tsx";

/** A card of the overview. Without `when` it always has something to say. */
export interface HomeCard { when?: () => boolean; body: () => JSX.Element }

/** The headline of a card that leads to its page. `days` are those it adds up, so the page opens on them. */
const Lead = (props: { value: number; sub: JSX.Element; to: string; name: string; days?: Range }) => (
  <button type="button" class="worth" aria-label={`${props.name}, ${money(props.value)}`} onClick={() => { if (props.days) setRange(props.days); go(props.to); }}>
    <span class="worth-head"><b class="glim-num"><Rolling value={props.value} format={money} bare /></b><span class="chev" aria-hidden="true"><Glyph name="IconForward" size={14} /></span></span>
    <span class="sb">{props.sub}</span>
  </button>
);

const Look = (props: { art: string; name: string; sub: string; to: string }) => (
  <button type="button" class="yearcard" onClick={() => go(props.to)}>
    <span class="yearcard-art" aria-hidden="true"><Picture art={props.art} /><i /><i /><i /></span>
    <span class="tx"><b>{props.name}</b><span class="sb">{props.sub}</span></span>
    <span class="chev" aria-hidden="true"><Glyph name="IconForward" size={14} /></span>
  </button>
);
export const ReviewCard = () => (
  <Card title={t("Review")} hueIndex={6}>
    <Look art={coverOf(monthToShow())} name={t("Your {month}", { month: monthName(monthToShow()) })} sub={t("What stood out, and what is coming up")} to={`rueckblick/${monthToShow()}`} />
    <Look art="p-feuerwerk" name={t("Your year {year}", { year: yearToShow() })} sub={t("What cost a lot, where you often went and what was left")} to="rueckblick" />
  </Card>
);

function MonthCard() {
  const out = () => spentAll(monthRange(thisMonth()));
  const usual = createMemo(() => ordinary(thisMonth()));
  const byNow = () => usual()[Number(today().slice(8)) - 1];
  const whole = () => usual().at(-1) ?? 0;
  const compared = () => {
    if (!whole()) return t("spent");
    const more = out() - byNow();
    return Math.abs(more) < 10 ? t("spent, about the same as usual") : t(more > 0 ? "spent, {sum} more than usual" : "spent, {sum} less than usual", { sum: euros(Math.abs(more)) });
  };
  return (
    <Card title={t("This month")} hint={t("Compared with what you have usually spent by this day.")} hueIndex={1}>
      <Lead name={t("This month")} value={out()} to="auswertung" days={monthRange(thisMonth())} sub={compared()} />
      <Show when={whole() > 0}>
        <Bar share={out() / whole()} mark={Math.min(1, byNow() / whole())} />
        <p class="from after">{t("A whole month usually costs you about {sum}.", { sum: euros(whole()) })}</p>
      </Show>
    </Card>
  );
}

function WhatForCard() {
  const month = () => monthRange(thisMonth());
  const list = createMemo(() => spentParts(month()).slice(0, 4));
  return (
    <Card title={t("Spending in {month}", { month: monthName(thisMonth()) })} hueIndex={5}>
      <Show when={list().length} fallback={<EmptyState nested art="empty" title={t("Nothing this month yet.")} />}>
        <div class="rows"><For each={list()}>{({ name, sum }) => <Row name={name ? named(name) : t("No category")} value={euros(sum)} tile={<CategoryTile name={name} />} below={<Bar share={sum / list()[0].sum} tint={state.categories.find((c) => c.name === name)?.hue} />} onClick={() => toCategory(name, month())} />}</For></div>
      </Show>
    </Card>
  );
}

function DeadlineCard() {
  const left = (by: string) => daysBetween(today(), by);
  return (
    <Card title={t("Cancellation deadlines")} hueIndex={2}>
      <div class="rows">
        <For each={deadlines().slice(0, 3)}>
          {({ c, by }) => <Row name={c.name} sub={t("by {day}", { day: farDay(by) })} tile={<CategoryTile name={c.category} sub={lastDebit(c.name)?.sub} />} value={left(by) <= 60 ? plural(left(by), "1 day", "{n} days") : undefined} ask={left(by) <= 14} onClick={() => open({ kind: c.theirs ? "contract" : "cancel", id: c.name })} />}
        </For>
      </div>
    </Card>
  );
}

function GoalsCard() {
  const saved = () => state.goals.reduce((s, g) => s + g.saved, 0);
  const target = () => state.goals.reduce((s, g) => s + ownTarget(g), 0);
  return (
    <Card title={t("Savings goals")} hueIndex={3}>
      <Show when={state.goals.length} fallback={<EmptyState nested art="empty-storage" title={t("What are you saving for right now?")} action={<Action label={t("Create a savings goal")} glyph="IconAdd" onClick={() => open({ kind: "goal" })} />} />}>
        <Lead name={t("Savings goals")} value={saved()} to="ziele" sub={t("of {sum} set aside", { sum: euros(target()) })} />
        <div class="goaltiles"><For each={state.goals.slice(0, 3)}>{(g) => <button type="button" class="goaltile" onClick={() => open({ kind: "goal", id: g.id })}><PicRing share={inside(g) / g.target} art={g.art} name={g.name} /><span class="nm">{g.name}</span><b class="glim-num">{euros(inside(g))}</b><span class="sb">{t("of {sum}", { sum: euros(g.target) })}</span></button>}</For></div>
      </Show>
    </Card>
  );
}

function LoansCard() {
  const d = createMemo(() => debts(state.loans));
  return (
    <Card title={t("Loans")} hint={t("What you still owe isn't taken off your net worth.")} hueIndex={6}>
      <Show when={state.loans.length} fallback={<EmptyState nested art="empty-protocol" title={t("Are you paying something off right now?")} action={<Action label={t("Add a loan")} glyph="IconAdd" onClick={() => open({ kind: "loan" })} />} />}>
        <Lead name={t("Loans")} value={d().left} to="kredite" sub={d().left > 0 ? t("still owed, debt-free in {month}", { month: farMonth(d().end) }) : t("all paid back")} />
        <div class="rows"><For each={state.loans.slice(0, 3)}>{(l) => <LoanRow l={l} />}</For></div>
      </Show>
    </Card>
  );
}

const LatestCard = () => (
  <Card title={t("Latest transactions")} hueIndex={0}>
    <Show when={state.bookings.length} fallback={<EmptyState nested art="empty" title={t("There are no transactions here yet.")} />}>
      <div class="rows"><For each={state.bookings.slice(0, 4)}>{(b) => <BookingRow b={b} day={relativeDay(b.day, today())} />}</For></div>
      <Action label={t("All transactions")} glyph="IconViewList" wide onClick={() => showBookings({})} />
    </Show>
  </Card>
);

const ProjectsCard = () => (
  <Card title={t("Collections")} hueIndex={2}>
    <Show when={state.projects.length} fallback={<EmptyState nested art="empty-shares" title={t("Nothing collected yet.")} action={<Action label={t("Create")} glyph="IconAdd" onClick={() => open({ kind: "project" })} />} />}>
      <div class="rows"><For each={state.projects.toSorted((a, b) => b.to.localeCompare(a.to)).slice(0, 2)}>{(p) => <ProjectRow p={p} />}</For></div>
      <Action label={t("View all")} glyph="IconFolder" wide onClick={() => go("projekte")} />
    </Show>
  </Card>
);

const DividendsCard = () => (
  <Card title={t("Dividends")} hueIndex={3}>
    <Lead name={t("Dividends")} value={paid()} to={bestDepot() ? `konto/${bestDepot().id}` : "vermoegen"} sub={t("paid out this year")} />
    <Show when={nextPayout()}>{(next) => <p class="from after">{t("Another {sum} is expected in {month}.", { month: farMonth(next().month), sum: money(next().sum) })}</p>}</Show>
  </Card>
);

/** Everything the overview can show beside its first five cards. */
export const MORE: Record<Exclude<CardId, "vermoegen" | "ki" | "grenzen" | "offen" | "kommt">, HomeCard> = {
  ziele: { body: () => <GoalsCard /> },
  kredite: { body: () => <LoansCard /> },
  jahr: { body: () => <ReviewCard /> },
  monat: { body: () => <MonthCard /> },
  wofuer: { body: () => <WhatForCard /> },
  zuletzt: { body: () => <LatestCard /> },
  fristen: { when: () => deadlines().length > 0, body: () => <DeadlineCard /> },
  projekte: { body: () => <ProjectsCard /> },
  dividenden: { when: () => paid() > 0, body: () => <DividendsCard /> },
  kasse: { when: () => !!state.pot, body: () => <PotCard /> },
};
