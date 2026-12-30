import { For, Show, createMemo, createSignal, onCleanup, type JSX } from "solid-js";
import { Card } from "@glimstone/solid";
import { AccountTile } from "./bank-tile.tsx";
import { thisMonth, today } from "./calendar.ts";
import { INCOME, total } from "./data.ts";
import { euros, money, shortDay } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { locale, named, t } from "./i18n.ts";
import { PERIODS, daysOf, type Period } from "./periods.ts";
import { heldBy } from "./persons.ts";
import { worthText } from "./prices.ts";
import { freeLabel, isShort } from "./shortfall.ts";
import { state, type Sheet } from "./state.ts";
import { active, free, open, payday, prefer, spending, worthOf } from "./store.ts";
import { Action, Row, Switch, Tile, go } from "./ui.tsx";
import { RangeWheels } from "./wheels.tsx";

const goOpen = (to: string, sheet: Sheet) => { go(to); setTimeout(() => open(sheet), 60); };
/** Until somebody turned the wheels, a span of one's own is the running month. */
const period = (): Period => { const p = state.widget.period; return p.kind === "own" && !p.from ? { ...p, from: `${thisMonth()}-01`, to: today() } : p; };

function figures() {
  const { shows } = state.widget;
  const days = daysOf(period());
  const account = active().find((a) => a.id === shows);
  const list = state.bookings.filter((b) => b.day >= days.from && b.day <= days.to && (!account || b.account === account.id));
  const all = shows === "all";
  return {
    period: days.label, label: account ? named(account.name) : all ? t("Everything together") : isShort(free().left) ? freeLabel() : t("Left to spend until {day}", { day: shortDay(payday().day) }),
    value: account ? worthText(account) : money(all ? active().reduce((s, a) => s + worthOf(a), 0) : Math.abs(free().left)),
    out: -total(spending(list)) || 0, in: total(list.filter((b) => b.category === INCOME)),
  };
}

function Widget(props: { live?: boolean }) {
  let held = 0;
  let skip = false;
  const f = createMemo(figures);
  const show = (s: string) => (state.widget.hide ? s.replace(/[\d.,]*\d/, "•••") : s);
  const drop = () => clearTimeout(held);
  const down = () => {
    if (!props.live) return;
    skip = false;
    held = window.setTimeout(() => { skip = true; open({ kind: "widget" }); }, 450);
  };
  onCleanup(drop);
  return (
    <div class="widget" onContextMenu={(e) => e.preventDefault()} onPointerDown={down} onPointerUp={drop} onPointerLeave={drop} onPointerCancel={drop}>
      <button type="button" class="widget-open" aria-label={`${f().label}, ${show(f().value)}. ${t("Open the app")}`} disabled={!props.live} onClick={() => { if (!skip) go("uebersicht"); }}>
        <span class="sb">{f().label}</span>
        <span class="widget-figure glim-num">{show(f().value)}</span>
        <span class="widget-pair">
          <span><span class="sb">{t("Spending {period}", { period: f().period })}</span><b class="glim-num">{show(euros(f().out))}</b></span>
          <span><span class="sb">{t("Income {period}", { period: f().period })}</span><b class="glim-num">{show(euros(f().in))}</b></span>
        </span>
      </button>
      <button type="button" class="widget-add" aria-label={t("Add a transaction")} disabled={!props.live} onClick={() => { if (!skip) goOpen("buchungen", { kind: "add" }); }}><Glyph name="IconAdd" size={22} /></button>
    </div>
  );
}

function Shows() {
  const row = (id: string, name: string, tile: JSX.Element, sub?: string) => <Row name={name} sub={sub} tile={tile} picked={id === state.widget.shows} plain onClick={() => prefer({ widget: { ...state.widget, shows: id } })} />;
  return <div class="rows">{row("free", t("What is left to spend"), <Tile art="geldbeutel" />)}<For each={active()}>{(a) => row(a.id, named(a.name), <AccountTile a={a} />, heldBy(a))}</For>{row("all", t("Everything together"), <Tile art="tresor" />)}</div>;
}
/** The span the widget adds up spending and income for. */
function Span() {
  const kind = () => state.widget.period.kind;
  const put = (part: Partial<Period>) => prefer({ widget: { ...state.widget, period: { ...period(), ...part } } });
  return (
    <div class="stack">
      <div class="chips halves" role="radiogroup" aria-label={t("Period")}><For each={PERIODS}>{([id, name]) => <button type="button" role="radio" aria-checked={id === kind()} class="chip" onClick={() => put({ kind: id })}>{name}</button>}</For></div>
      <Show when={kind() === "own"}><RangeWheels from={period().from} to={period().to} onPick={(from, to) => put({ from, to })} /></Show>
    </div>
  );
}
const Discreet = () => <Switch label={t("Hide amounts")} art="h-theatermaske" checked={state.widget.hide} onChange={(hide) => prefer({ widget: { ...state.widget, hide } })} />;
export const WidgetChoice = () => (
  <>
    <Shows />
    <h3 class="cap">{t("Spending and income")}</h3>
    <Span />
    <Discreet />
  </>
);

export function WidgetPage() {
  return (
    <div class="stack gap">
      <Widget />
      <Card title={t("Shows")} hueIndex={0}><Shows /></Card>
      <Card title={t("Spending and income")} hueIndex={1}><Span /></Card>
      <Card title={t("Home screen")} hueIndex={2}><Discreet /></Card>
      <Action label={t("Put it on the home screen")} glyph="IconPhone" main wide onClick={() => go("startbildschirm")} />
    </div>
  );
}

/** A made-up phone home screen, so the widget can be judged where it will sit. */
export function HomeScreen() {
  const [now, setNow] = createSignal(new Date());
  const clock = setInterval(() => setNow(new Date()), 1000);
  onCleanup(() => clearInterval(clock));
  return (
    <div class="launcher">
      <p class="launcher-clock glim-num">{now().toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" })}<span>{now().toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long" })}</span></p>
      <Widget live />
      <div class="launcher-apps">
        <i /><i /><i />
        <button type="button" aria-label={t("Open the app")} onClick={() => go("uebersicht")}><Glyph name="IconWallet" size={28} /></button>
        <i /><i /><i /><i />
      </div>
    </div>
  );
}
