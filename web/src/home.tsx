import { For, Show, createMemo } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { finds, headline } from "./ask.tsx";
import { AccountPocket } from "./accounts.tsx";
import { isCut } from "./bank-times.ts";
import { useReorder } from "./cards.tsx";
import { thisMonth, today } from "./calendar.ts";
import { toCategory } from "./charts.tsx";
import { unclear } from "./crossings.ts";
import type { Bank } from "./data.ts";
import { drag } from "./drag.ts";
import { daysBetween, euros, money, monthName, shortDay, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { lastChances } from "./guarantee.ts";
import { HEADS } from "./heads.tsx";
import { named, plural, t } from "./i18n.ts";
import { MORE, type HomeCard } from "./more-cards.tsx";
import { CrossingAsk } from "./parts.tsx";
import { monthRange } from "./periods.ts";
import { doubts } from "./prices.ts";
import { sentence } from "./refusals.ts";
import { setOnDevice, state, type CardId, type HeadId } from "./state.ts";
import { active, dayOf, due, ideaOf, linkRefund, nameOfBooking, open, openComing, payday, placeOf, prefer, refundIdeas, showBookings, sortBooking, spentOn, tell, worthOf } from "./store.ts";
import { Swipes } from "./swipe.tsx";
import { Action, BookingRow, CategoryTile, Ring, Rolling, Row, Spark, Tile, go, useWidth } from "./ui.tsx";

const PlaceTile = (props: { b: Parameters<typeof placeOf>[0] }) => <CategoryTile name={placeOf(props.b).category} sub={placeOf(props.b).sub} />;

function WorthCard() {
  let strip!: HTMLDivElement;
  drag(() => strip, "x");
  const all = () => active().reduce((s, a) => s + worthOf(a), 0);
  const last = () => state.worth.at(-1);
  const compared = () => {
    const before = last();
    if (!before) return plural(active().length, "in one account", "across {n} accounts");
    const more = all() - before.value;
    return t(more < 0 ? "{sum} less than at the end of {month}" : "{sum} more than at the end of {month}", { sum: euros(Math.abs(more)), month: monthName(before.month) });
  };
  return (
    <Card title={t("My net worth")} hueIndex={0}>
      <Show when={active().length} fallback={<EmptyState nested art="empty-connections" title={t("No account connected yet")} action={<Action label={t("Add an account")} glyph="IconAdd" onClick={() => open({ kind: "connect" })} />} />}>
        <button type="button" class="worth" aria-label={`${t("My net worth")}, ${money(all())}`} onClick={() => go("vermoegen")}>
          <span class="worth-head"><b class="glim-num"><Rolling value={all()} format={money} bare /></b><span class="chev" aria-hidden="true"><Glyph name="IconForward" size={14} /></span></span>
          <span class="sb">{compared()}</span>
          <For each={doubts(active())}>{(line) => <span class="sb">{line}</span>}</For>
          <Show when={all() > 0 && last()}><Spark values={[...state.worth.map((w) => w.value), all()]} /></Show>
        </button>
      </Show>
      <div ref={strip} class="pocket"><For each={active()}>{(a) => <AccountPocket a={a} />}</For></div>
    </Card>
  );
}

const noticed = () => (state.ki.finds ? finds() : []);
const KiCard = () => (
  <Card title={t("Your AI")} hueIndex={4}>
    <Show when={state.ki.review}><p class="said">{headline()}</p></Show>
    <Show when={noticed().length}>
      <div class="rows finds">
        <For each={noticed()}>{(x) => <div class="find"><Row name={x.name} sub={x.sub} tile={<Tile art={x.art} />} plain onClick={() => open(x.to)} /><button type="button" class="icon" aria-label={t("Hide {name}", { name: x.name })} title={t("Hide")} onClick={() => prefer({ seen: [...state.seen, x.id] })}><Glyph name="IconClose" size={14} /></button></div>}</For>
      </div>
    </Show>
    <div class="acts">
      <Show when={state.ki.review}><Action label={t("Tell me more")} glyph="IconPie" onClick={() => open({ kind: "ki-month", month: thisMonth() })} /></Show>
      <Show when={state.ki.ask}><Action label={t("Ask something")} glyph="IconKi" onClick={() => go("fragen")} /></Show>
    </div>
  </Card>
);

function LimitsCard() {
  const limited = () => state.categories.filter((c) => c.limit);
  return (
    <Card title={t("Spending limits")} hueIndex={1}>
      <Show when={limited().length} fallback={<EmptyState nested art="empty" title={t("No limit set yet")} action={<Action label={t("Go to Insights")} glyph="IconPie" onClick={() => go("auswertung")} />} />}>
        <div class="rings">
          <For each={limited()}>
            {(c) => {
              const left = () => c.limit! - spentOn(c.name, thisMonth());
              return (
                <button type="button" class="ringbox" onClick={() => toCategory(c.name, monthRange(thisMonth()))}>
                  <Ring share={1 - left() / c.limit!} tint={c.hue} name={c.name} over={left() < 0} />
                  <span class="nm">{named(c.name)}</span>
                  <span class={left() < 0 ? "sb over" : "sb"}>{left() < 0 ? t("{sum} over", { sum: euros(-left()) }) : t("{sum} left", { sum: euros(left()) })}</span>
                </button>
              );
            }}
          </For>
        </div>
      </Show>
    </Card>
  );
}

const FEW = 3;
/** Banks that let nobody in any more, or soon will not. */
const ending = () => state.banks.filter((b) => isCut(b) || b.givenUp || (b.until && daysBetween(today(), b.until) <= 7));
function ends(b: Bank) {
  if (isCut(b) || b.givenUp) return sentence(b.trouble!);
  const days = daysBetween(today(), b.until!);
  return days < 0 ? t("Access has expired") : days === 0 ? t("Access expires today") : days === 1 ? t("Access expires tomorrow") : t("Access expires in {days} days", { days });
}
const loose = () => state.bookings.filter((b) => !b.category && !b.fix);

function TodoCard() {
  const single = createMemo(() => (loose().length > FEW ? [] : loose()));
  const ideas = createMemo(() => loose().filter(ideaOf).length);
  return (
    <Card title={t("Waiting for you")} hueIndex={2}>
      <div class="rows">
        <Show when={state.offers.length <= FEW} fallback={<Row name={t("{n} accounts shared with you", { n: state.offers.length })} sub={t("Would you like to see them?")} tile={<Tile glyph="IconAccounts" />} onClick={() => open({ kind: "offer", id: state.offers[0].account })} />}>
          <For each={state.offers}>{(o) => <Row name={o.name} sub={t("Would you like to see this account?")} tile={<Tile glyph="IconAccounts" />} onClick={() => open({ kind: "offer", id: o.account })} />}</For>
        </Show>
        <Show when={loose().length > FEW}>
          <Row name={plural(loose().length, "{n} transactions without a category", "{n} transactions without a category")} tile={<CategoryTile name={null} />} onClick={() => showBookings({ category: "Ohne Kategorie" })} />
          <Show when={ideas()}><Row name={plural(ideas(), "1 suggestion from your AI", "{n} suggestions from your AI")} sub={t("Would you like to use them?")} tile={<Tile art="c-ki" />} onClick={() => open({ kind: "suggested" })} /></Show>
        </Show>
        <For each={single()}>
          {(b) => (
            <Show when={ideaOf(b)} fallback={<BookingRow b={b} />}>
              {(idea) => <Row name={b.name} sub={t("Does this belong to {category}?", { category: named(idea().sub ?? idea().category) })} tile={<CategoryTile name={idea().category} sub={idea().sub} />} end={<Action label={t("Yes")} glyph="IconCheck" onClick={() => sortBooking(b.id, idea(), true)} />} />}
            </Show>
          )}
        </For>
        <For each={refundIdeas()}>
          {({ b, to }) => <Row name={b.name} sub={t("{sum} back for {day}?", { sum: money(b.amount), day: shortDay(to.day) })} tile={<Tile art="tausch" />} end={<><button type="button" class="icon" aria-label={t("No")} title={t("No")} onClick={() => tell({ do: "unlinkRefund", id: b.id })}><Glyph name="IconClose" size={14} /></button><Action label={t("Yes")} glyph="IconCheck" onClick={() => linkRefund(b.id, to.id)} /></>} />}
        </For>
        <For each={unclear().slice(0, FEW)}>{(c) => <CrossingAsk c={c} />}</For>
        <Show when={state.candidates.length <= FEW} fallback={<Row name={t("{n} possible contracts", { n: state.candidates.length })} tile={<Tile art="y-vertrag" />} onClick={() => go("vertraege")} />}>
          <For each={state.candidates}>{(c) => <Row name={c.name} sub={t("Is this a contract?")} tile={<PlaceTile b={c} />} onClick={() => go("vertraege")} />}</For>
        </Show>
        <Show when={lastChances().length <= FEW} fallback={<Row name={t("{n} warranties run out soon", { n: lastChances().length })} tile={<Tile art="beleg" />} onClick={() => showBookings({ guarantee: true })} />}>
          <For each={lastChances()}>{(b) => <Row name={nameOfBooking(b)} sub={t("Warranty only until {day}", { day: shortDay(b.guarantee!) })} tile={<Tile art="beleg" />} onClick={() => open({ kind: "booking", id: b.id })} />}</For>
        </Show>
        <For each={ending()}>{(b) => <Row name={b.name} sub={ends(b)} tile={<Tile art="z-bank" />} end={<Action label={t("Renew")} glyph="IconRetry" onClick={() => open({ kind: "connect", way: b.via, bank: b.name })} />} />}</For>
      </div>
    </Card>
  );
}

const salary = () => (payday().amount > 0 ? [payday()] : []);
const ComingCard = () => (
  <Card title={t(salary().length ? "Until payday on {day}" : "Until the month ends on {day}", { day: shortDay(payday().day) })} hueIndex={3}>
    <div class="rows">
      <For each={[...due(), ...salary()]}>{(b) => <Row name={b.name} sub={dayOf(b)} tile={<PlaceTile b={b} />} value={signed(b.amount)} onClick={() => openComing(b)} />}</For>
    </div>
  </Card>
);

const PARTS: Record<CardId, HomeCard> = {
  ...MORE,
  vermoegen: { body: () => <WorthCard /> },
  ki: { when: () => state.ki.on && (state.ki.review || noticed().length > 0), body: () => <KiCard /> },
  grenzen: { body: () => <LimitsCard /> },
  offen: { when: () => state.offers.length > 0 || loose().length + ending().length + state.candidates.length > 0 || refundIdeas().length + unclear().length + lastChances().length > 0, body: () => <TodoCard /> },
  kommt: { when: () => due().length + salary().length > 0, body: () => <ComingCard /> },
};

export function Home() {
  let list!: HTMLDivElement;
  const width = useWidth();
  const wide = () => width() !== "phone";
  // Somebody waits for the answer to an offer, so that is asked even where the card is switched off.
  const off = (c: CardId) => state.hidden.includes(c) && !(c === "offen" && state.offers.length);
  const shown = createMemo(() => state.cards.filter((c) => !off(c) && (PARTS[c].when?.() ?? true)));
  useReorder(() => list, shown, () => !wide());
  const column = (ids: () => CardId[]) => <For each={ids()}>{(c) => PARTS[c].body()}</For>;
  return (
    <div class="grid home">
      <Swipes class="heads" pages={HEADS} at={state.head} onAt={(id) => setOnDevice({ head: id as HeadId })} />
      <div ref={list} class="cards"><Show when={wide()} fallback={column(shown)}>{[0, 1].map((side) => <div class="stack">{column(() => shown().filter((_, i) => i % 2 === side))}</div>)}</Show></div>
      <Action label={t("Customise cards")} glyph="IconSliders" wide onClick={() => open({ kind: "cards" })} />
    </div>
  );
}
