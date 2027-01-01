import { For, Show, createEffect, createMemo, untrack } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { thisMonth, today } from "./calendar.ts";
import { categoryPage } from "./categories.tsx";
import { CourseCards, CourseTop, FlowCards, FlowTop, toCategory } from "./charts.tsx";
import { INCOME, type Booking, type Category, type Tint } from "./data.ts";
import { flowOf, spentAll } from "./flows.ts";
import { euros, longDay, money, monthName, relativeDay, shortDay } from "./format.ts";
import { named, t } from "./i18n.ts";
import { DayLine, MonthLine, PeriodSelect, monthSteps, useDay } from "./monthline.tsx";
import { isLong, monthCount, monthOf, monthRange, running, when, type Range } from "./periods.ts";
import { ProjectRow } from "./projects.tsx";
import { coverOf, monthToShow, yearToShow } from "./slides.ts";
import { WHOLE, state } from "./state.ts";
import { backParts, bookedIn, bookingsIn, filterOf, held, kindOf, open, openComing, payday, range, showBookings, shownRange, spending, spentIn, spentParts, usual } from "./store.ts";
import { Swipes, type SwipePage } from "./swipe.tsx";
import { Action, Bar, BookingRow, CategoryTile, Hero, Limited, Picture, Row, Tile, go, nav } from "./ui.tsx";

/** Days for a short stretch, months for a long one, with the same way to look into them. */
const SpendingLine = (props: { at: number; onPick: (i: number) => void; list: Booking[]; of: (r: Range) => number; name: string; tint?: Tint; limit?: number | null; sign?: number }) => (
  <Show when={isLong(range())} fallback={<DayLine range={range()} list={props.list} sign={props.sign} at={props.at} onPick={props.onPick} tint={props.tint} limit={monthOf(range()) ? props.limit : undefined} />}>
    <MonthLine series={[{ name: props.name, of: props.of }]} tint={props.tint} limit={props.limit} limitName={t("Limit")} />
  </Show>
);

function SpendTop() {
  const shown = createMemo(shownRange);
  const long = () => isLong(shown());
  const { at, last, day, pick } = useDay(shown);
  const partly = () => !long() && at() < last();
  const out = createMemo(() => spentAll(partly() ? { kind: "own", from: shown().from, to: day() } : shown()));
  const line = () => {
    if (partly()) return longDay(day());
    if (running(shown())) return t("up to today");
    if (long()) return t("{amount} a month on average", { amount: euros(out() / monthCount(shown())) });
    if (!monthOf(shown())) return t("{amount} a day", { amount: euros(out() / (last() + 1)) });
    const { left } = flowOf(shown());
    return left < 0 ? t("{amount} more out than in", { amount: euros(-left) }) : t("{amount} left over", { amount: euros(left) });
  };
  return (
    <div class="stack">
      <Hero label={partly() ? t("Spent up to {day}", { day: shortDay(day()) }) : t("Spent {when}", { when: when(shown()) })} value={out()} format={money} months={monthSteps(range())}>
        <span class="hero-line">{line()}</span>
      </Hero>
      <SpendingLine at={at()} onPick={pick} list={spending(bookingsIn(shown()))} of={spentAll} name={t("Spending")} />
    </div>
  );
}
function SpendCards() {
  const shown = createMemo(shownRange);
  const month = () => monthOf(shown());
  const spent = createMemo(() => spentParts(shown()).map((p) => ({ ...p, often: (month() && p.name && usual(p.name)) || 0 })));
  const list = createMemo(() => [...spent(), ...backParts(shown()).map((p) => ({ ...p, often: 0 }))]);
  const most = createMemo(() => Math.max(...spent().map((c) => Math.max(c.sum, c.often))));
  const under = (c: { sum: number; often: number }) => (c.sum < 0 ? undefined : isLong(shown()) ? t("{amount} a month", { amount: euros(c.sum / monthCount(shown())) }) : c.often > 0 && c.sum - c.often >= 10 ? t("{amount} more than usual", { amount: euros(c.sum - c.often) }) : undefined);
  const looked = () => {
    const chosen = month();
    const id = chosen && chosen !== thisMonth() ? chosen : monthToShow();
    return bookedIn(monthRange(id)).length ? id : undefined;
  };
  const income = createMemo(() => state.categories.filter((c) => c.kind === "in").flatMap((c) => [...c.subs.map((s) => s.name), null].map((sub) => ({ name: c.name, sub: sub ?? undefined, sum: spentIn(c.name, shown(), sub) }))).filter((x) => x.sum > 0).sort((a, b) => b.sum - a.sum));
  const coming = () => {
    if (!running(shown())) return [];
    const p = payday();
    return [...bookingsIn(shown()).filter((b) => b.day > today() && kindOf(b.category) === "in"), ...(p.amount > 0 && p.day <= shown().to ? [p] : [])];
  };
  const aside = createMemo(() => state.categories.filter((c) => c.kind && c.kind !== "in").map((c) => ({ name: c.name, sum: spentIn(c.name, shown()) })).filter((c) => c.sum > 0));
  const newest = createMemo(() => state.projects.toSorted((a, b) => b.from.localeCompare(a.from)));
  return (
    <>
      <Card title={t("Spending")} hint={month() ? t("The mark shows what you usually spend in a whole month.") : undefined} hueIndex={0}>
        <Show when={list().length} fallback={<EmptyState nested art="empty" title={t("You spent nothing in this period.")} />}>
          <Limited items={list()} first={6} all={t("All categories")} render={(c) => (
            <Row name={named(c.name ?? "Ohne Kategorie")} value={c.sum < 0 ? t("{amount} back", { amount: euros(-c.sum) }) : euros(c.sum)} under={under(c)} tile={<CategoryTile name={c.name} />}
              below={c.sum > 0 && <Bar share={c.sum / most()} mark={c.often / most()} tint={state.categories.find((x) => x.name === c.name)?.hue} />}
              onClick={() => toCategory(c.name, shown())} />
          )} />
        </Show>
      </Card>
      <Card title={t("Income|all of it")} hueIndex={3}>
        <Show when={coming().length || income().length} fallback={<EmptyState nested art="empty" title={t("No money came in during this period.")} />}>
          <div class="rows">
            <For each={coming()}>{(b) => <Row name={b.sub ? named(b.sub) : b.name} sub={t("Due on {day}", { day: shortDay(b.day) })} value={euros(b.amount)} tile={<CategoryTile name={b.category} sub={b.sub} />} onClick={() => ("due" in b ? openComing(b) : open({ kind: "booking", id: b.id }))} />}</For>
            <For each={income()}>{({ name, sub, sum }) => <Row name={named(sub ?? name)} value={euros(sum)} tile={<CategoryTile name={name} sub={sub} />} onClick={() => showBookings({ category: name, sub: sub ?? WHOLE, ...filterOf(shown()) })} />}</For>
          </div>
        </Show>
        <Action label={t("All income")} glyph="IconViewList" wide onClick={() => toCategory(INCOME, shown())} />
      </Card>
      <Show when={aside().length > 0}>
        <Card title={t("Everything else")} hint={t("This money stays with you. You set it aside or move it between your accounts.")} hueIndex={5}>
          <div class="rows"><For each={aside()}>{(c) => <Row name={named(c.name)} value={euros(c.sum)} tile={<CategoryTile name={c.name} />} onClick={() => toCategory(c.name, shown())} />}</For></div>
        </Card>
      </Show>
      <Card title={t("Collections")} hint={t("What something has cost altogether, across all categories.")} hueIndex={2}>
        <div class="rows"><For each={newest().slice(0, 4)}>{(p) => <ProjectRow p={p} />}</For></div>
        <Show when={newest().length} fallback={<Action label={t("Create a collection")} glyph="IconAdd" wide onClick={() => open({ kind: "project" })} />}><Action label={t("See all")} glyph="IconFolder" wide onClick={() => go("projekte")} /></Show>
      </Card>
      <Card title={t("Review")} hueIndex={4}>
        <div class="rows">
          <Show when={looked()}>{(m) => <Row name={t("Your {month}", { month: monthName(m()) })} sub={t("What stood out, and what is coming up")} tile={<Tile art={coverOf(m())} />} onClick={() => go(`rueckblick/${m()}`)} />}</Show>
          <Row name={t("Your year {year}", { year: yearToShow() })} sub={t("A review to swipe through")} tile={<Tile art="p-feuerwerk" />} onClick={() => go("rueckblick")} />
        </div>
      </Card>
    </>
  );
}

const VIEWS: SwipePage[] = [
  { id: "auswertung", name: t("Spending"), body: () => <SpendTop /> },
  { id: "geldfluss", name: t("Cash flow"), body: () => <FlowTop /> },
  { id: "verlauf", name: t("Trend"), body: () => <CourseTop /> },
];
const cardsOf = (view: string) => (view === "geldfluss" ? <FlowCards /> : view === "verlauf" ? <CourseCards /> : <SpendCards />);
/** Three ways to look at the same days, side by side on a strip. What belongs to the one in view follows below. */
export function Analysis(props: { view: string }) {
  const month = () => (state.ki.on && state.ki.review ? monthOf(shownRange()) : null);
  const show = (id: string) => { if (location.hash !== `#/${id}`) { nav.replaced = true; location.replace(`#/${id}`); } };
  return (
    <div class="stack views">
      <div class="grid two">
        <div class="stack">
          <Swipes pages={VIEWS} at={props.view} onAt={show} />
          <Show when={month()} fallback={<PeriodSelect />}>{(m) => <div class="pair period"><PeriodSelect /><Action label={t("Explain this")} glyph="IconKi" wide onClick={() => open({ kind: "ki-month", month: m() })} /></div>}</Show>
        </div>
        <Show when={props.view} keyed>{(view) => <div class="stack gap">{cardsOf(view)}</div>}</Show>
      </div>
    </div>
  );
}

export function CategoryPage(props: { name: string }) {
  const c = held(() => state.categories, untrack(() => props.name));
  createEffect(() => {
    const now = c()?.name ?? props.name;
    if (now !== props.name) { nav.replaced = true; location.replace(categoryPage(now)); }
  });
  return <Show when={c()} fallback={<p class="nothing">{t("There's no such category.")}</p>}>{(c) => <CategoryView c={c()} />}</Show>;
}
function CategoryView(props: { c: Category }) {
  const name = () => props.c.name;
  const kind = () => props.c.kind;
  const shown = createMemo(shownRange);
  const long = () => isLong(shown());
  const now = () => running(shown());
  const { at, last, day, pick } = useDay(shown);
  const partly = () => !long() && at() < last();
  const spent = createMemo(() => spentIn(name(), partly() ? { kind: "own", from: shown().from, to: day() } : shown()));
  const list = createMemo(() => bookingsIn(shown()).filter((b) => b.category === name()));
  const counted = () => list().filter((b) => (kind() || !b.aside) && (kind() !== "move" || b.amount < 0));
  const parts = createMemo(() => [...props.c.subs.map((s) => s.name), undefined].map((sub) => ({ sub, sum: spentIn(name(), shown(), sub ?? null) })).filter((p) => p.sum > 0).sort((a, b) => b.sum - a.sum));
  const line = () => {
    const { limit } = props.c;
    if (long()) return t("{amount} a month on average", { amount: euros(spent() / monthCount(shown())) });
    if (limit && monthOf(shown())) return spent() > limit ? t("{amount} over your limit", { amount: euros(spent() - limit) }) : t(now() ? "{amount} left until your limit" : "{amount} under your limit", { amount: euros(limit - spent()) });
    const often = usual(name());
    return often !== null ? t("usually about {amount} a month", { amount: euros(often) }) : now() ? t("up to today") : t("{amount} a day", { amount: euros(spent() / (at() + 1)) });
  };
  const label = () => {
    if (partly()) return t("Up to {day}", { day: shortDay(day()) });
    const name = `${when(shown())[0].toUpperCase()}${when(shown()).slice(1)}`;
    return now() ? t("{when} so far", { when: name }) : name;
  };
  const edit = () => <Action label={t("Edit")} glyph="IconPencil" wide onClick={() => open({ kind: "category", id: name() })} />;
  return (
    <div class="stack views">
      <div class="grid two">
        <div class="stack">
          <span class="portrait" aria-hidden="true"><Picture art={props.c.art} letter={named(name())} tint={props.c.hue} /></span>
          <Hero label={label()} value={spent()} format={money} months={monthSteps(range())}>
            <span class="hero-line">{line()}</span>
          </Hero>
          <SpendingLine at={at()} onPick={pick} list={counted()} sign={kind() === "in" ? 1 : -1} of={(r) => spentIn(name(), r)} name={named(name())} tint={props.c.hue} limit={props.c.limit} />
          <Show when={kind()} fallback={<><PeriodSelect /><div class="pair"><Action label={props.c.limit ? t("Change limit") : t("Set a limit")} glyph="IconPie" wide onClick={() => open({ kind: "limit", id: name() })} />{edit()}</div></>}><div class="pair period"><PeriodSelect />{edit()}</div></Show>
        </div>
        <div class="stack gap">
          <Show when={parts().length > 0 && props.c.subs.length > 0}>
            <Card title={t("Breakdown")} hueIndex={1}>
              <div class="rows"><For each={parts()}>{({ sub, sum }) => <Row name={named(sub ?? WHOLE)} tile={<CategoryTile name={name()} sub={sub} />} value={euros(sum)} below={<Bar share={sum / parts()[0].sum} tint={props.c.hue} />} onClick={() => showBookings({ category: name(), sub: sub ?? WHOLE, ...filterOf(shown()) })} />}</For></div>
            </Card>
          </Show>
          <Card title={t("Transactions")} hueIndex={0}>
            <Show when={list().length} fallback={<EmptyState nested art="empty" title={now() ? t("Nothing this month yet.") : t("There was nothing in this period.")} />}>
              <Limited items={list()} all={t("Show all")} to={() => showBookings({ category: name(), ...filterOf(shown()) })} render={(b) => <BookingRow b={b} day={relativeDay(b.day, today())} />} />
            </Show>
          </Card>
        </div>
      </div>
    </div>
  );
}
