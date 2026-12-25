import { Card, EmptyState, Selector } from "@glimstone/solid";
import { For, Match, Show, Switch, createMemo, createSignal, type JSX } from "solid-js";
import { bringBack } from "./account-window.tsx";
import { AccountCard, AccountHead, AccountLine } from "./accounts.tsx";
import { balanceFrom } from "./bank-times.ts";
import { thisMonth, today } from "./calendar.ts";
import { CoinTile } from "./coins.tsx";
import type { Account } from "./data.ts";
import { Dividends } from "./dividends.tsx";
import { ahead } from "./forecast.ts";
import { coins, euros, longDay, money, monthName, price, relativeDay, shortDay, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { daysIn } from "./periods.ts";
import { doubts, worthText } from "./prices.ts";
import { state } from "./state.ts";
import { active, bankOf, closeWithout, effect, heldIn, homeOf, inMonth, open, placeOf, positionsOf, prefer, showBookings, synced, typeOf, worthOf } from "./store.ts";
import { Action, BookingRow, CategoryTile, Curve, Facts, Hero, Limited, Row, Seg, SheetFrame } from "./ui.tsx";
import { WealthPager } from "./wealth.tsx";

const Doubts = (props: { of: Account[] }) => <For each={doubts(props.of)}>{(line) => <span class="hero-line">{line}</span>}</For>;

export function Worth() {
  const [older, setOlder] = createSignal(false);
  const [picked, setPicked] = createSignal<number | null>(null);
  const shelved = () => state.accounts.filter((a) => a.archived);
  const shown = createMemo(() => [...active(), ...(older() ? shelved() : [])]);
  const points = createMemo(() => {
    const all = active().reduce((s, a) => s + worthOf(a), 0);
    return [...state.worth.map((w) => ({ label: monthName(w.month), v: w.value, say: `${monthName(w.month)}, ${euros(w.value)}` })), { label: "heute", v: all, say: `Heute, ${euros(all)}` }];
  });
  const last = () => points().length - 1;
  const at = () => Math.min(picked() ?? last(), last());
  const here = () => points()[at()];
  const since = () => here().v - points()[0].v;
  return (
    <div class="grid two">
      <div class="stack">
        <Hero label={at() === last() ? "Alles zusammen" : `Ende ${here().label}`} value={here().v} format={money}>
          <span class="hero-line">{at() ? `${euros(Math.abs(since()))} ${since() < 0 ? "weniger" : "mehr"} als im ${points()[0].label}` : "Hier beginnt die Aufzeichnung"}</span>
          <Show when={at() === last()}><Doubts of={active()} /></Show>
        </Hero>
        <WealthPager points={points()} at={at()} onPick={(i) => setPicked(i === last() ? null : i)} />
      </div>
      <div class="stack">
        <div class="listhead">
          <h2 class="cap">Konten</h2>
          <Selector label="Darstellung" inline labels="glyph" hue={false} items={[{ id: "cards", label: "Kacheln", glyph: () => <Glyph name="IconLayoutCards" size={18} /> }, { id: "list", label: "Liste", glyph: () => <Glyph name="IconViewList" size={18} /> }]} value={state.dense ? "list" : "cards"} onChange={(v) => void prefer({ dense: v === "list" })} />
        </div>
        <Show when={shown().length > 0} fallback={<EmptyState nested art="empty-connections" title="Noch kein Konto verbunden" />}>
          <section class={state.dense ? "accounts dense" : "accounts"} aria-label="Konten"><For each={shown()}>{(a) => <Show when={state.dense} fallback={<AccountCard a={a} />}><AccountLine a={a} /></Show>}</For></section>
        </Show>
        <Show when={shelved().length > 0}><Action label={older() ? "Archiv ausblenden" : `Archivierte Konten (${shelved().length})`} glyph="IconArchive" wide onClick={() => setOlder(!older())} /></Show>
      </div>
    </div>
  );
}

const Depot = (props: { a: Account }) => (
  <Card title="Im Depot" hueIndex={1}>
    <div class="rows"><For each={heldIn(props.a)}>{(p) => <Row name={p.name} sub={p.paid === null ? undefined : `${signed((p.price - p.paid) * p.pieces)} seit dem Kauf`} value={money(p.pieces * p.price)} onClick={() => open({ kind: "position", id: p.id })} />}</For></div>
    <Show when={!heldIn(props.a).length}><EmptyState nested art="empty" title={props.a.balance && !positionsOf(props.a).length ? "Einzelne Anlagen sind hier nicht bekannt." : "Hier liegt gerade nichts."} /></Show>
  </Card>
);

function Coins(props: { a: Account }) {
  const list = createMemo(() => (props.a.coins ?? []).map(([sign, n]) => ({ sign, n, name: state.coins[sign]?.name ?? sign, price: state.coins[sign]?.price })).sort((a, b) => b.n * (b.price ?? 0) - a.n * (a.price ?? 0)));
  return (
    <Card title="Krypto" hint="Den Kurs holt die App selbst bei CoinGecko ab." hueIndex={2}>
      <div class="rows"><For each={list()}>{(c) => <Row name={c.name} sub={coins(c.n, c.sign)} tile={<CoinTile sign={c.sign} />} value={c.price === undefined ? undefined : money(c.n * c.price)} under={c.price === undefined ? undefined : `Kurs ${(c.price < 10 ? price : euros)(c.price)}`} />}</For></div>
      <Show when={!list().length}><EmptyState nested art="empty" title="Hier liegt gerade nichts." /></Show>
    </Card>
  );
}

const mineOf = (id: string) => state.bookings.filter((b) => b.account === id);
const from = (a: Account) => balanceFrom(a, bankOf(a));
const Latest = (props: { id: string }) => (
  <Card title="Zuletzt" hueIndex={0}>
    <Limited items={mineOf(props.id)} all="Alle anzeigen" to={() => showBookings({}, props.id)} render={(b) => <BookingRow b={b} day={relativeDay(b.day, today())} />} />
  </Card>
);
const Edit = (props: { a: Account }) => <Action label="Bearbeiten" glyph="IconPencil" wide onClick={() => open({ kind: "account", id: props.a.id })} />;
const Back = (props: { a: Account }) => <Show when={props.a.archived}><Action label="Zurückholen" glyph="IconRestore" main wide onClick={() => void bringBack(props.a)} /></Show>;

export function AccountPage(props: { id: string }) {
  const account = () => state.accounts.find((a) => a.id === props.id);
  return (
    <Show when={account()} fallback={<p class="nothing">Dieses Konto gibt es nicht.</p>}>
      {(a) => (
        <Switch fallback={<MoneyPage a={a()} />}>
          <Match when={typeOf(a()) === "krypto"}>
            <div class="grid two">
              <div class="stack">
                <AccountHead a={a()}><Hero label="Wert heute" value={worthOf(a())} format={() => worthText(a())}><span class="hero-line">{from(a())}</span><Doubts of={[a()]} /></Hero></AccountHead>
                <Show when={a().address}>{(address) => <p class="from center">{address().slice(0, 6)}…{address().slice(-4)}</p>}</Show>
                <Back a={a()} />
                <Edit a={a()} />
              </div>
              <div class="stack gap"><Coins a={a()} /><Show when={mineOf(a().id).length > 0}><Latest id={a().id} /></Show></div>
            </div>
          </Match>
          <Match when={typeOf(a()) === "depot"}>
            <div class="grid two">
              <div class="stack">
                <AccountHead a={a()}><Hero label="Wert heute" value={worthOf(a())} format={money}><span class="hero-line">{positionsOf(a()).length ? `davon ${money(a().balance)} nicht angelegt` : from(a())}</span></Hero></AccountHead>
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

/** An account with money on it, day by day through the month or through the next three. */
function MoneyPage(props: { a: Account }) {
  const [picked, setPicked] = createSignal<number | null>(null);
  const [far, setFar] = createSignal(false);
  const now = () => Number(today().slice(8)) - 1;
  const at = () => picked() ?? now();
  const recent = createMemo(() => mineOf(props.a.id));
  const points = createMemo(() => {
    const list = [...inMonth(thisMonth()).filter((b) => b.account === props.a.id), ...state.upcoming.filter((u) => u.day.startsWith(thisMonth()) && homeOf(u.account) === props.a.id)];
    const till = (day: string) => list.reduce((sum, b) => (b.day <= day ? sum + effect(props.a, b) : sum), 0);
    const before = props.a.balance - till(today());
    return Array.from({ length: daysIn(thisMonth()) }, (_, i) => {
      const day = `${thisMonth()}-${String(i + 1).padStart(2, "0")}`;
      const v = before + till(day);
      return { v, label: shortDay(day), say: `${longDay(day)}, ${money(v)}`, list: list.filter((b) => b.day === day) };
    });
  });
  const here = () => points()[at()];
  const line = () => (at() === now() ? from(props.a) : here().list.length ? here().list.map((b) => b.name || "Korrektur").join(", ") : "Keine Buchung an diesem Tag");
  const looksAhead = () => typeOf(props.a) === "giro" && !props.a.archived && recent().length > 0;
  const choice = () => <Show when={looksAhead()}><Seg label="Zeitraum" items={[["month", "Dieser Monat"], ["far", "Nächste 3 Monate"]]} value={far() ? "far" : "month"} onChange={(v) => setFar(v === "far")} /></Show>;
  const forward = () => far() && looksAhead();
  return (
    <div class="grid two">
      <div class="stack">
        <Show when={!forward()} fallback={<Ahead a={props.a} choice={choice()} />}>
          <AccountHead a={props.a}>
            <Hero label={at() === now() ? "Kontostand heute" : at() < now() ? `Am ${here().label}` : `Voraussichtlich am ${here().label}`} value={here().v} format={money}><span class="hero-line">{line()}</span></Hero>
          </AccountHead>
          {choice()}
          <Show when={recent().length > 0}><Curve points={points()} now={now()} at={at()} onPick={(i) => setPicked(i === now() ? null : i)} step label={`Tag im ${monthName(thisMonth())}`} /></Show>
        </Show>
        <Back a={props.a} />
        <Show when={!synced(props.a) && !props.a.archived} fallback={<Edit a={props.a} />}>
          <Action label="Buchung eintragen" glyph="IconAdd" main wide onClick={() => open({ kind: "add", account: props.a.id })} />
          <div class="pair"><Action label="Stand korrigieren" glyph="IconSliders" wide onClick={() => open({ kind: "balance", id: props.a.id })} /><Edit a={props.a} /></div>
        </Show>
      </div>
      <Show when={!forward()} fallback={<BigOnes id={props.a.id} />}>
        <Show when={recent().length > 0} fallback={<p class="nothing">Auf diesem Konto gab es noch keine Buchungen.</p>}><Latest id={props.a.id} /></Show>
      </Show>
    </div>
  );
}

/** The balance of the next three months, with its lowest point named. */
function Ahead(props: { a: Account; choice: JSX.Element }) {
  const days = createMemo(() => ahead(props.a.id));
  const [at, setAt] = createSignal(0);
  const here = () => days()[at()];
  const low = createMemo(() => days().reduce((m, d) => (d.v < m.v ? d : m)));
  return (
    <>
      <AccountHead a={props.a}>
        <Hero label={at() ? `Voraussichtlich am ${shortDay(here().day)}` : "Kontostand heute"} value={here().v} format={money}>
          <span class="hero-line">{at() === 0 ? `Am wenigsten sind es am ${shortDay(low().day)}, etwa ${euros(low().v)}` : here().list.length ? here().list.map((e) => e.name).join(", ") : "Keine feste Abbuchung an diesem Tag"}</span>
        </Hero>
      </AccountHead>
      {props.choice}
      <Curve points={days().map((d) => ({ v: d.v, label: shortDay(d.day), say: `${longDay(d.day)}, etwa ${euros(d.v)}` }))} now={0} at={at()} onPick={setAt} label="Tag in den nächsten drei Monaten" />
      <Show when={low().v < 0}><p class="note warn" role="status">Am {shortDay(low().day)} fehlen voraussichtlich {euros(-low().v)}.</p></Show>
      <p class="from center">Gerechnet mit deinem Gehalt, deinen Verträgen und dem, was du sonst im Monat ausgibst.</p>
    </>
  );
}
const BIG = 100;
function BigOnes(props: { id: string }) {
  const list = createMemo(() => ahead(props.id).flatMap((d) => d.list.filter((e) => e.amount <= -BIG).map((e) => ({ ...e, day: d.day }))));
  const place = (name: string) => placeOf({ name, category: null });
  return (
    <Card title="Größere Abbuchungen" hueIndex={3}>
      <Limited items={list()} all="Alle anzeigen" first={6} render={(e) => <Row name={e.name} sub={shortDay(e.day)} tile={<CategoryTile name={place(e.name).category} sub={place(e.name).sub} />} value={money(-e.amount)} onClick={e.contract ? () => open({ kind: "contract", id: e.contract! }) : undefined} />} />
      <Show when={!list().length}><EmptyState nested art="empty" title="In den nächsten drei Monaten kommt nichts Größeres." /></Show>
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
          <div class="head"><p class="big glim-num">{money(p().pieces * p().price)}</p><Show when={p().paid !== null && p().pieces}><p class="quiet">{signed((p().price - p().paid!) * p().pieces)} seit dem Kauf</p></Show></div>
          <Facts list={[["Stück", p().pieces.toLocaleString("de-DE", { maximumFractionDigits: 6 })], ["Kurs", price(p().price)], ...(p().paid === null ? [] : [["Kaufkurs", price(p().paid!)] as [string, string]]), ["ISIN", p().isin]]} />
        </SheetFrame>
      )}
    </Show>
  );
}
