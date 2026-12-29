import { For, Show, createMemo, type JSX } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { thisMonth, today } from "./calendar.ts";
import { deadlines } from "./cancel.tsx";
import { toCategory } from "./charts.tsx";
import { ordinary, spentAll } from "./flows.ts";
import { daysBetween, euros, farDay, farMonth, money, monthName, relativeDay } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { inside, ownTarget } from "./goal-end.ts";
import { LoanRow } from "./loan-pages.tsx";
import { debts } from "./loans.ts";
import { bestDepot, nextPayout, paid } from "./payouts.ts";
import { monthRange, type Range } from "./periods.ts";
import { PotCard } from "./pot.tsx";
import { ProjectRow } from "./projects.tsx";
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

export const YearCard = () => (
  <Card title="Dein Jahr" hueIndex={6}>
    <button type="button" class="yearcard" onClick={() => go("rueckblick")}>
      <span class="yearcard-art" aria-hidden="true"><Picture art="p-feuerwerk" /><i /><i /><i /></span>
      <span class="tx"><b>Dein Jahr {thisMonth().slice(0, 4)}</b><span class="sb">Was teuer war, wo du oft warst und was übrig blieb</span></span>
      <span class="chev" aria-hidden="true"><Glyph name="IconForward" size={14} /></span>
    </button>
  </Card>
);

function MonthCard() {
  const out = () => spentAll(monthRange(thisMonth()));
  const usual = createMemo(() => ordinary(thisMonth()));
  const byNow = () => usual()[Number(today().slice(8)) - 1];
  const whole = () => usual().at(-1) ?? 0;
  const compared = () => {
    if (!whole()) return "ausgegeben";
    const more = out() - byNow();
    return Math.abs(more) < 10 ? "ausgegeben, so viel wie sonst" : `ausgegeben, ${euros(Math.abs(more))} ${more > 0 ? "mehr" : "weniger"} als sonst`;
  };
  return (
    <Card title="Dieser Monat" hint="Verglichen wird mit dem, was du sonst bis zu diesem Tag ausgegeben hast." hueIndex={1}>
      <Lead name="Dieser Monat" value={out()} to="auswertung" days={monthRange(thisMonth())} sub={compared()} />
      <Show when={whole() > 0}>
        <Bar share={out() / whole()} mark={Math.min(1, byNow() / whole())} />
        <p class="from after">Ein ganzer Monat kostet dich sonst etwa {euros(whole())}.</p>
      </Show>
    </Card>
  );
}

function WhatForCard() {
  const month = () => monthRange(thisMonth());
  const list = createMemo(() => spentParts(month()).slice(0, 4));
  return (
    <Card title={`Ausgaben im ${monthName(thisMonth())}`} hueIndex={5}>
      <Show when={list().length} fallback={<EmptyState nested art="empty" title="In diesem Monat noch nichts." />}>
        <div class="rows"><For each={list()}>{({ name, sum }) => <Row name={name ?? "Ohne Kategorie"} value={euros(sum)} tile={<CategoryTile name={name} />} below={<Bar share={sum / list()[0].sum} tint={state.categories.find((c) => c.name === name)?.hue} />} onClick={() => toCategory(name, month())} />}</For></div>
      </Show>
    </Card>
  );
}

function DeadlineCard() {
  const left = (by: string) => daysBetween(today(), by);
  return (
    <Card title="Kündigungsfristen" hueIndex={2}>
      <div class="rows">
        <For each={deadlines().slice(0, 3)}>
          {({ c, by }) => <Row name={c.name} sub={`bis ${farDay(by)}`} tile={<CategoryTile name={c.category} sub={lastDebit(c.name)?.sub} />} value={left(by) <= 60 ? (left(by) === 1 ? "1 Tag" : `${left(by)} Tage`) : undefined} ask={left(by) <= 14} onClick={() => open({ kind: c.theirs ? "contract" : "cancel", id: c.name })} />}
        </For>
      </div>
    </Card>
  );
}

function GoalsCard() {
  const saved = () => state.goals.reduce((s, g) => s + g.saved, 0);
  const target = () => state.goals.reduce((s, g) => s + ownTarget(g), 0);
  return (
    <Card title="Sparziele" hueIndex={3}>
      <Show when={state.goals.length} fallback={<EmptyState nested art="empty-storage" title="Worauf sparst du gerade?" action={<Action label="Sparziel anlegen" glyph="IconAdd" onClick={() => open({ kind: "goal" })} />} />}>
        <Lead name="Sparziele" value={saved()} to="ziele" sub={`von ${euros(target())} zurückgelegt`} />
        <div class="goaltiles"><For each={state.goals.slice(0, 3)}>{(g) => <button type="button" class="goaltile" onClick={() => open({ kind: "goal", id: g.id })}><PicRing share={inside(g) / g.target} art={g.art} name={g.name} /><span class="nm">{g.name}</span><b class="glim-num">{euros(inside(g))}</b><span class="sb">von {euros(g.target)}</span></button>}</For></div>
      </Show>
    </Card>
  );
}

function LoansCard() {
  const d = createMemo(() => debts(state.loans));
  return (
    <Card title="Kredite" hint="Was du noch schuldest, ist von deinem Vermögen nicht abgezogen." hueIndex={6}>
      <Show when={state.loans.length} fallback={<EmptyState nested art="empty-protocol" title="Zahlst du gerade etwas ab?" action={<Action label="Kredit eintragen" glyph="IconAdd" onClick={() => open({ kind: "loan" })} />} />}>
        <Lead name="Kredite" value={d().left} to="kredite" sub={d().left > 0 ? `noch offen, schuldenfrei im ${farMonth(d().end)}` : "alles zurückgezahlt"} />
        <div class="rows"><For each={state.loans.slice(0, 3)}>{(l) => <LoanRow l={l} />}</For></div>
      </Show>
    </Card>
  );
}

const LatestCard = () => (
  <Card title="Letzte Buchungen" hueIndex={0}>
    <Show when={state.bookings.length} fallback={<EmptyState nested art="empty" title="Hier gibt es noch keine Buchungen." />}>
      <div class="rows"><For each={state.bookings.slice(0, 4)}>{(b) => <BookingRow b={b} day={relativeDay(b.day, today())} />}</For></div>
      <Action label="Alle Buchungen" glyph="IconViewList" wide onClick={() => showBookings({})} />
    </Show>
  </Card>
);

const ProjectsCard = () => (
  <Card title="Sammlungen" hueIndex={2}>
    <Show when={state.projects.length} fallback={<EmptyState nested art="empty-shares" title="Noch nichts gesammelt." action={<Action label="Anlegen" glyph="IconAdd" onClick={() => open({ kind: "project" })} />} />}>
      <div class="rows"><For each={state.projects.toSorted((a, b) => b.to.localeCompare(a.to)).slice(0, 2)}>{(p) => <ProjectRow p={p} />}</For></div>
      <Action label="Alle ansehen" glyph="IconFolder" wide onClick={() => go("projekte")} />
    </Show>
  </Card>
);

const DividendsCard = () => (
  <Card title="Dividenden" hueIndex={3}>
    <Lead name="Dividenden" value={paid()} to={bestDepot() ? `konto/${bestDepot().id}` : "vermoegen"} sub="in diesem Jahr ausgezahlt" />
    <Show when={nextPayout()}>{(next) => <p class="from after">Im {farMonth(next().month)} kommen voraussichtlich {money(next().sum)} dazu.</p>}</Show>
  </Card>
);

/** Everything the overview can show beside its first five cards. */
export const MORE: Record<Exclude<CardId, "vermoegen" | "ki" | "grenzen" | "offen" | "kommt">, HomeCard> = {
  ziele: { body: () => <GoalsCard /> },
  kredite: { body: () => <LoansCard /> },
  jahr: { body: () => <YearCard /> },
  monat: { body: () => <MonthCard /> },
  wofuer: { body: () => <WhatForCard /> },
  zuletzt: { body: () => <LatestCard /> },
  fristen: { when: () => deadlines().length > 0, body: () => <DeadlineCard /> },
  projekte: { body: () => <ProjectsCard /> },
  dividenden: { when: () => paid() > 0, body: () => <DividendsCard /> },
  kasse: { when: () => !!state.pot, body: () => <PotCard /> },
};
