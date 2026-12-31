import { Card, EmptyState, Selector } from "@glimstone/solid";
import { For, Match, Show, Switch, createMemo, createSignal, type JSX } from "solid-js";
import { bringBack } from "./account-window.tsx";
import { AccountCard, AccountHead, AccountLine } from "./accounts.tsx";
import { balanceFrom } from "./bank-times.ts";
import { thisMonth, today } from "./calendar.ts";
import { CoinTile } from "./coins.tsx";
import type { Account } from "./data.ts";
import { Dividends } from "./dividends.tsx";
import { ahead, later, monthOn } from "./forecast.ts";
import { coins, euros, longDay, money, monthName, price, relativeDay, shortDay, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { locale, t } from "./i18n.ts";
import { heldBy } from "./persons.ts";
import { doubts, worthText } from "./prices.ts";
import { sortOf } from "./sorts.ts";
import { state } from "./state.ts";
import { active, bankOf, closeWithout, dayOf, heldIn, isDepot, isMine, isPlainDepot, open, placeOf, positionsOf, prefer, showBookings, synced, worthOf } from "./store.ts";
import { Action, BookingRow, CategoryTile, Curve, Facts, Hero, Hint, Limited, Row, Seg, SheetFrame } from "./ui.tsx";
import { WealthPager } from "./wealth.tsx";

const Doubts = (props: { of: Account[] }) => <For each={doubts(props.of)}>{(line) => <span class="hero-line">{line}</span>}</For>;

export function Worth() {
  const [older, setOlder] = createSignal(false);
  const [picked, setPicked] = createSignal<number | null>(null);
  const shelved = () => state.accounts.filter((a) => a.archived);
  const shown = createMemo(() => [...active(), ...(older() ? shelved() : [])]);
  const points = createMemo(() => {
    const all = active().reduce((s, a) => s + worthOf(a), 0);
    return [...state.worth.map((w) => ({ label: monthName(w.month), v: w.value, say: `${monthName(w.month)}, ${euros(w.value)}` })), { label: t("today"), v: all, say: t("Today, {sum}", { sum: euros(all) }) }];
  });
  const last = () => points().length - 1;
  const at = () => Math.min(picked() ?? last(), last());
  const here = () => points()[at()];
  const since = () => here().v - points()[0].v;
  const compared = () => {
    const values = { sum: euros(Math.abs(since())), month: points()[0].label };
    return since() < 0 ? t("{sum} less than in {month}", values) : t("{sum} more than in {month}", values);
  };
  return (
    <div class="grid two">
      <div class="stack">
        <Hero label={at() === last() ? t("All together") : t("End of {month}", { month: here().label })} value={here().v} format={money}>
          <span class="hero-line">{at() ? compared() : t("The record starts here")}</span>
          <Show when={at() === last()}><Doubts of={active()} /></Show>
        </Hero>
        <WealthPager points={points()} at={at()} onPick={(i) => setPicked(i === last() ? null : i)} />
      </div>
      <div class="stack">
        <div class="listhead">
          <h2 class="cap">{t("Accounts")}</h2>
          <Selector label={t("View|of the accounts")} labels="glyph" hue={false} items={[{ id: "cards", label: t("Tiles"), glyph: () => <Glyph name="IconLayoutCards" size={18} /> }, { id: "list", label: t("List"), glyph: () => <Glyph name="IconViewList" size={18} /> }]} value={state.dense ? "list" : "cards"} onChange={(v) => void prefer({ dense: v === "list" })} />
        </div>
        <Show when={shown().length > 0} fallback={<EmptyState nested art="empty-connections" title={t("No account connected yet")} />}>
          <section class={state.dense ? "accounts dense" : "accounts"} aria-label={t("Accounts")}><For each={shown()}>{(a) => <Show when={state.dense} fallback={<AccountCard a={a} />}><AccountLine a={a} /></Show>}</For></section>
        </Show>
        <Show when={shelved().length > 0}><Action label={older() ? t("Hide the archive") : t("Archived accounts ({n})", { n: shelved().length })} glyph="IconArchive" wide onClick={() => setOlder(!older())} /></Show>
      </div>
    </div>
  );
}

const Depot = (props: { a: Account }) => (
  <Card title={t("Holdings")} hueIndex={1}>
    <div class="rows"><For each={heldIn(props.a)}>{(p) => <Row name={p.name} sub={p.paid === null ? undefined : t("{sum} since you bought it", { sum: signed((p.price - p.paid) * p.pieces) })} value={money(p.pieces * p.price)} onClick={() => open({ kind: "position", id: p.id })} />}</For></div>
    <Show when={!heldIn(props.a).length}><EmptyState nested art="empty" title={props.a.balance && !positionsOf(props.a).length ? t("The individual investments aren't known here.") : t("There's nothing here right now.")} /></Show>
  </Card>
);

function Coins(props: { a: Account }) {
  const list = createMemo(() => (props.a.coins ?? []).map(([sign, n]) => ({ sign, n, name: state.coins[sign]?.name ?? sign, price: state.coins[sign]?.price })).sort((a, b) => b.n * (b.price ?? 0) - a.n * (a.price ?? 0)));
  return (
    <Card title={t("Crypto")} hint={t("The app gets the prices from CoinGecko itself.")} hueIndex={2}>
      <div class="rows"><For each={list()}>{(c) => <Row name={c.name} sub={coins(c.n, c.sign)} tile={<CoinTile sign={c.sign} />} value={c.price === undefined ? undefined : money(c.n * c.price)} under={c.price === undefined ? undefined : t("Price {price}", { price: (c.price < 10 ? price : euros)(c.price) })} />}</For></div>
      <Show when={!list().length}><EmptyState nested art="empty" title={t("There's nothing here right now.")} /></Show>
    </Card>
  );
}

const mineOf = (id: string) => state.bookings.filter((b) => b.account === id);
const from = (a: Account) => heldBy(a) ?? balanceFrom(a, bankOf(a));
const Latest = (props: { id: string }) => (
  <Card title={t("Recent")} hueIndex={0}>
    <Limited items={mineOf(props.id)} all={t("Show all")} to={() => showBookings({}, props.id)} render={(b) => <BookingRow b={b} day={relativeDay(b.day, today())} />} />
  </Card>
);
/** Only whoever holds an account can change it. */
const Edit = (props: { a: Account }) => <Show when={isMine(props.a)}><Action label={t("Edit")} glyph="IconPencil" wide onClick={() => open({ kind: "account", id: props.a.id })} /></Show>;
const Back = (props: { a: Account }) => <Show when={props.a.archived && isMine(props.a)}><Action label={t("Bring back")} glyph="IconRestore" main wide onClick={() => void bringBack(props.a)} /></Show>;

export function AccountPage(props: { id: string }) {
  const account = () => state.accounts.find((a) => a.id === props.id);
  return (
    <Show when={account()} fallback={<p class="nothing">{t("This account doesn't exist.")}</p>}>
      {(a) => (
        <Switch fallback={<MoneyPage a={a()} />}>
          <Match when={a().kind === "krypto"}>
            <div class="grid two">
              <div class="stack">
                <AccountHead a={a()}><Hero label={t("Value today")} value={worthOf(a())} format={() => worthText(a())}><span class="hero-line">{from(a())}</span><Doubts of={[a()]} /></Hero></AccountHead>
                <Show when={a().address}>{(address) => <p class="from center">{address().slice(0, 6)}…{address().slice(-4)}</p>}</Show>
                <Back a={a()} />
                <Edit a={a()} />
              </div>
              <div class="stack gap"><Coins a={a()} /><Show when={mineOf(a().id).length > 0}><Latest id={a().id} /></Show></div>
            </div>
          </Match>
          <Match when={isDepot(a()) && !isPlainDepot(a())}>
            <div class="grid two">
              <div class="stack">
                <AccountHead a={a()}><Hero label={t("Value today")} value={worthOf(a())} format={money}><span class="hero-line">{positionsOf(a()).length ? t("{sum} of it not invested", { sum: money(a().balance) }) : from(a())}</span></Hero></AccountHead>
                <Back a={a()} />
                <Edit a={a()} />
              </div>
              <div class="stack gap"><Depot a={a()} /><Show when={positionsOf(a()).length > 0}><Dividends a={a()} /></Show><Show when={mineOf(a().id).length > 0}><Latest id={a().id} /></Show></div>
            </div>
          </Match>
        </Switch>
      )}
    </Show>
  );
}

const Later = (props: { a: Account }) => <Show when={later(props.a).length}><span class="hero-line">{t("Transactions for later days aren't included here yet.")}</span></Show>;

/** An account with money on it, day by day through the month or through the next three. */
function MoneyPage(props: { a: Account }) {
  const [picked, setPicked] = createSignal<number | null>(null);
  const [far, setFar] = createSignal(false);
  const now = () => Number(today().slice(8)) - 1;
  const at = () => picked() ?? now();
  const recent = createMemo(() => mineOf(props.a.id));
  const points = createMemo(() => monthOn(props.a).map(({ day, v, list }) => ({ v, label: shortDay(day), say: `${longDay(day)}, ${money(v)}`, list })));
  const here = () => points()[at()];
  const line = () => (at() === now() ? from(props.a) : here().list.length ? here().list.map((b) => b.name || t("Correction")).join(", ") : t("No transaction on this day"));
  const looksAhead = () => props.a.kind === "giro" && sortOf(props.a) !== "kreditkarte" && !props.a.archived && recent().length > 0;
  const choice = () => <Show when={looksAhead()}><Seg label={t("Period")} items={[["month", t("This month")], ["far", t("Next 3 months")]]} value={far() ? "far" : "month"} onChange={(v) => setFar(v === "far")} /></Show>;
  const forward = () => far() && looksAhead();
  return (
    <div class="grid two">
      <div class="stack">
        <Show when={!forward()} fallback={<Ahead a={props.a} choice={choice()} />}>
          <AccountHead a={props.a}>
            <Hero label={at() === now() ? (isDepot(props.a) ? t("Value today") : t("Balance today")) : at() < now() ? t("On {day}", { day: here().label }) : t("Expected on {day}", { day: here().label })} value={here().v} format={money}><span class="hero-line">{line()}</span><Show when={at() === now()}><Later a={props.a} /></Show></Hero>
          </AccountHead>
          {choice()}
          <Show when={recent().length > 0}><Curve points={points()} now={now()} at={at()} onPick={(i) => setPicked(i === now() ? null : i)} step label={t("Day in {month}", { month: monthName(thisMonth()) })} /></Show>
        </Show>
        <Back a={props.a} />
        <Show when={!synced(props.a) && !props.a.archived} fallback={<Edit a={props.a} />}>
          <Action label={t("Add a transaction")} glyph="IconAdd" main wide onClick={() => open({ kind: "add", account: props.a.id })} />
          <div class={isMine(props.a) ? "pair" : "stack"}><Action label={t("Correct the balance")} glyph="IconSliders" wide onClick={() => open({ kind: "balance", id: props.a.id })} /><Edit a={props.a} /></div>
        </Show>
      </div>
      <Show when={!forward()} fallback={<BigOnes a={props.a} />}>
        <Show when={recent().length > 0} fallback={<p class="nothing">{t("There haven't been any transactions on this account yet.")}</p>}><Latest id={props.a.id} /></Show>
      </Show>
    </div>
  );
}

/** The balance of the next three months, with its lowest point named. */
function Ahead(props: { a: Account; choice: JSX.Element }) {
  const days = createMemo(() => ahead(props.a));
  const [at, setAt] = createSignal(0);
  const here = () => days()[at()];
  const low = createMemo(() => days().reduce((m, d) => (d.v < m.v ? d : m)));
  return (
    <>
      <AccountHead a={props.a}>
        <Hero label={<>{at() ? t("Expected on {day}", { day: shortDay(here().day) }) : t("Balance today")}<Hint tip={t("The line takes in your salary, your contracts and what else you spend in a month.")} /></>} value={here().v} format={money}>
          <span class="hero-line">{at() === 0 ? t("Lowest on {day}, about {sum}", { day: shortDay(low().day), sum: euros(low().v) }) : here().list.length ? here().list.map((e) => e.name).join(", ") : t("No regular payment on this day")}</span>
          <Show when={at() === 0}><Later a={props.a} /></Show>
        </Hero>
      </AccountHead>
      {props.choice}
      <Curve points={days().map((d) => ({ v: d.v, label: shortDay(d.day), say: t("{day}, about {sum}", { day: longDay(d.day), sum: euros(d.v) }) }))} now={0} at={at()} onPick={setAt} label={t("Day in the next three months")} />
      <Show when={low().v < 0}><p class="note warn" role="status">{t("You'll probably be {sum} short on {day}.", { day: shortDay(low().day), sum: euros(-low().v) })}</p></Show>
    </>
  );
}
const BIG = 100;
function BigOnes(props: { a: Account }) {
  const list = createMemo(() => ahead(props.a).flatMap((d) => d.list.filter((e) => e.amount <= -BIG).map((e) => ({ ...e, day: d.day }))));
  return (
    <Card title={t("Larger payments")} hueIndex={3}>
      <Limited items={list()} all={t("Show all")} first={6} render={(e) => <Row name={e.name} sub={dayOf(e)} tile={<CategoryTile name={placeOf(e).category} sub={placeOf(e).sub} />} value={money(-e.amount)} onClick={e.contract ? () => open({ kind: "contract", id: e.contract! }) : undefined} />} />
      <Show when={!list().length}><EmptyState nested art="empty" title={t("Nothing big is coming up in the next three months.")} /></Show>
    </Card>
  );
}

export function PositionSheet(props: { id: string }) {
  const position = () => state.positions.find((p) => p.id === props.id);
  closeWithout(position);
  return (
    <Show when={position()}>
      {(p) => (
        <SheetFrame title={p().name}>
          <div class="head"><p class="big glim-num">{money(p().pieces * p().price)}</p><Show when={p().paid !== null && p().pieces}><p class="quiet">{t("{sum} since you bought it", { sum: signed((p().price - p().paid!) * p().pieces) })}</p></Show></div>
          <Facts list={[[t("Units"), p().pieces.toLocaleString(locale, { maximumFractionDigits: 6 })], [t("Price"), price(p().price)], ...(p().paid === null ? [] : [[t("Purchase price"), price(p().paid!)] as [string, string]]), ["ISIN", p().isin]]} />
        </SheetFrame>
      )}
    </Show>
  );
}
