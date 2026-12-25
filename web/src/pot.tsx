import { For, Show, createEffect, createMemo, createSignal, untrack, type Accessor } from "solid-js";
import { createStore } from "solid-js/store";
import { Card } from "@glimstone/solid";
import { useBusy } from "./busy.ts";
import type { Booking, Contract, Expense, Portion, Settlement, Transfer } from "./data.ts";
import { AmountInput, Field, Options, amountOnly } from "./fields.tsx";
import { asTyped, currencySign, farMonth, money, shortDay, toNumber } from "./format.ts";
import { arrived, byMonth, evenly, giveLine, givenLine, inOrder, isAbout, isEven, members, nameFor, owes, standingLine, transfers, withWhom } from "./pot.ts";
import { over } from "./rhythm.ts";
import { state } from "./state.ts";
import { bookingOf, close, closeWithout, held, isMine, kindOf, nameOfBooking, open, say, stillPaid, tell } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, BookingTile, Hero, Limited, Row, Seg, SheetFrame, Shut, Tile, accountName, go, saveFoot, useWidth, type FrameParts } from "./ui.tsx";

const ART = "z-hand";
const Who = (props: { id: string }) => <Tile text={nameFor(props.id).charAt(0).toUpperCase()} />;
const people = (n: number) => (n === 1 ? "1 Person" : `${n} Personen`);
const isMe = (id: string) => id === state.person.id;

const expenseOf = (b: Booking) => state.pot?.expenses.find((e) => e.booking === b.id && e.with);
/** Whether the user has paid this themselves, so that they can share it. */
const isShareable = (b: Booking) => !!state.pot && b.amount < 0 && !b.route && !b.fix && !kindOf(b.category) && state.accounts.some((a) => a.id === b.account && isMine(a)) && (stillPaid(b) > 0 || !!expenseOf(b));
/** Only whoever holds the account it is paid from can share a contract, and only while there is a debit to come. */
const isShareableContract = (c: Contract) => !!state.pot && !over(c) && (!c.account || state.accounts.some((a) => a.id === c.account && isMine(a)));
function sharedLine(portions: Portion[] | undefined) {
  if (!portions) return "Aus";
  const parts = portions.map((p) => p.amount);
  const mine = portions.find((p) => isMe(p.person))?.amount;
  return `${people(parts.length)}, ${isEven(parts) ? `je ${money(Math.min(...parts))}` : mine ? `du trägst ${money(mine)}` : "du trägst nichts"}`;
}
export const PotRow = (props: { b: Booking; onClick: () => void }) => <Show when={isShareable(props.b)}><Row class="at-pot" name="Für alle" sub={sharedLine(expenseOf(props.b)?.with)} tile={<Tile art={ART} />} onClick={() => props.onClick()} /></Show>;
export const ContractPotRow = (props: { c: Contract }) => <Show when={isShareableContract(props.c)}><div class="rows"><Row class="at-pot" name="Für alle" sub={sharedLine(props.c.with)} tile={<Tile art={ART} />} onClick={() => open({ kind: "shared", id: props.c.name })} /></div></Show>;

/** The step in a booking's window that says who bears it. */
export function potStep(b: Accessor<Booking>, done: () => void): FrameParts {
  return portionParts({
    before: expenseOf(b())?.with, sum: () => stillPaid(b()), turn: Number(b().id), leave: done,
    said: () => (stillPaid(b()) === -b().amount ? "So teilt ihr euch den Betrag" : "So viel ist nach der Erstattung noch übrig"),
    save: async (chosen) => {
      if (!(await tell({ do: "putCommon", id: b().id, with: chosen }))) return;
      done();
      say(`${nameOfBooking(b())} ist auf ${people(chosen.length)} verteilt.`);
    },
    undo: async () => {
      if (!(await tell({ do: "deleteCommon", id: b().id }))) return;
      done();
      say(`${nameOfBooking(b())} zählt wieder ganz für dich.`);
    },
  });
}

/** Says who bears the debits of a contract from the next one on. */
export function SharedContractWindow(props: { name: string }) {
  const name = untrack(() => props.name);
  const contract = held(() => state.contracts, name);
  closeWithout(contract);
  const width = useWidth();
  const leave = () => (width() === "phone" ? open({ kind: "contract", id: name }) : close());
  const parts = untrack(() => portionParts({
    before: contract()?.with, sum: () => contract()?.amount ?? 0, turn: Number(contract()?.id), leave,
    said: () => "So teilt ihr euch jede Abbuchung",
    note: "Das gilt ab der nächsten Abbuchung. Einen einzelnen Monat änderst du bei seiner Buchung.",
    save: async (chosen) => {
      if (!(await tell({ do: "putCommonContract", name, with: chosen }))) return;
      leave();
      say(`${name} wird ab der nächsten Abbuchung auf ${people(chosen.length)} verteilt.`);
    },
    undo: async () => {
      if (!(await tell({ do: "deleteCommonContract", name }))) return;
      leave();
      say(`${name} zahlst du ab der nächsten Abbuchung wieder allein.`);
    },
  }));
  return <SheetFrame title={parts.title!} at={parts.at} back={width() === "phone" ? leave : undefined} foot={parts.foot}>{parts.body}</SheetFrame>;
}

interface Splitting {
  before: Portion[] | undefined;
  sum: Accessor<number>;
  /** Where the odd cents start. */
  turn: number;
  said: Accessor<string>;
  note?: string;
  leave: () => void;
  save: (chosen: { person: string; amount?: number }[]) => Promise<void>;
  undo: () => Promise<void>;
}
/** Asks who bears how much of a sum. */
function portionParts({ before, sum, turn: first, said, note, leave, save, undo }: Splitting): FrameParts {
  const { busy, run } = useBusy();
  const everybody = members();
  const [way, setWay] = createSignal(before && !isEven(before.map((p) => p.amount)) ? "own" : "even");
  const [on, setOn] = createSignal(before ? before.map((p) => p.person) : everybody.map((p) => p.id));
  const [typed, setTyped] = createStore<Record<string, string>>(Object.fromEntries((before ?? []).map((p) => [p.person, asTyped(p.amount)])));
  const among = () => everybody.filter((p) => on().includes(p.id));
  const evenOf = (id: string) => evenly(sum(), among().length, first)[among().findIndex((p) => p.id === id)];
  const own = () => everybody.map((p) => ({ person: p.id, amount: toNumber(typed[p.id] ?? "") || 0 }));
  const rest = () => Math.round((sum() - own().reduce((s, p) => s + p.amount, 0)) * 100) / 100;
  const turn = (id: string) => setOn(on().includes(id) ? on().filter((x) => x !== id) : [...on(), id]);
  const change = (to: string) => {
    if (to === "own") setTyped(Object.fromEntries(everybody.map((p) => [p.id, on().includes(p.id) ? asTyped(evenOf(p.id)) : ""])));
    else setOn(own().filter((p) => p.amount > 0).map((p) => p.person));
    setWay(to);
  };
  const chosen = () => (way() === "own" ? own().filter((p) => p.amount > 0) : among().map((p) => ({ person: p.id })));
  const alone = () => chosen().every((p) => isMe(p.person));
  return {
    title: "Für alle", at: "pot", back: leave,
    foot: (
      <>
        <Show when={before}><Action label="Aufheben" glyph="IconUndo" class="away" disabled={busy()} onClick={() => run(undo)} /></Show>
        <Action label="Abbrechen" glyph="IconClose" onClick={leave} />
        <Action label={before ? "Speichern" : "Teilen"} glyph={before ? "IconSave" : "IconCheck"} main disabled={busy() || alone() || (way() === "own" && rest() !== 0)} onClick={() => run(() => save(chosen()))} />
      </>
    ),
    body: (
      <div class="stack">
        <div class="head"><p class="big glim-num">{money(sum())}</p><p class="quiet">{said()}</p></div>
        <Seg label="Wie geteilt wird" items={[["even", "Gleichmäßig"], ["own", "Eigene Beträge"]]} value={way()} onChange={change} />
        <Show when={way() === "even"} fallback={
          <>
            <For each={everybody}>{(p) => <div class="subfield part"><Who id={p.id} /><Field label={nameFor(p.id)} hint={`${nameFor(p.id)}, in ${currencySign()}`} value={typed[p.id] ?? ""} onChange={(text) => setTyped(p.id, text)} clean={amountOnly} number /></div>}</For>
            <p class={rest() < 0 ? "note warn" : "quiet center"} role={rest() < 0 ? "alert" : "status"}>{rest() < 0 ? `Das sind ${money(-rest())} zu viel.` : rest() > 0 ? `Es fehlen noch ${money(rest())}.` : "Das geht genau auf."}</p>
          </>
        }>
          <div class="rows">
            <For each={everybody}>
              {(p) => (
                <button type="button" role="switch" aria-checked={on().includes(p.id)} class="row" onClick={() => turn(p.id)}>
                  <Who id={p.id} /><span class="tx"><span class="nm">{nameFor(p.id)}</span></span>
                  <Show when={on().includes(p.id)}><span class="val glim-num">{money(evenOf(p.id))}</span></Show>
                  <span class="sw" aria-hidden="true"><i /></span>
                </button>
              )}
            </For>
          </div>
          <Show when={alone()}><p class="quiet center">Schalte noch jemanden dazu, dann könnt ihr teilen.</p></Show>
        </Show>
        <Show when={note}><p class="from">{note}</p></Show>
      </div>
    ),
  };
}

export const PotCard = () => (
  <Card title="Gemeinsame Kasse" hueIndex={4}>
    <div class="rows"><Row name={standingLine()} sub={owes() ? withWhom() : state.pot?.expenses.length ? undefined : "Noch habt ihr nichts geteilt"} tile={<Tile art={ART} />} onClick={() => go("kasse")} /></div>
  </Card>
);

const TransferRow = (props: { t: Transfer }) => (
  <Row
    name={giveLine(props.t)} sub={money(props.t.amount)} tile={<Who id={isMe(props.t.from) ? props.t.to : props.t.from} />}
    end={<Show when={isAbout(props.t, state.person.id)}><Action label="Beglichen" glyph="IconCheck" onClick={() => open({ kind: "settle", from: props.t.from, to: props.t.to })} /></Show>}
  />
);
const ExpenseRow = (props: { e: Expense }) => (
  <Row
    name={props.e.name} sub={`${nameFor(props.e.payer)}, ${shortDay(props.e.day)}`} tile={<Tile art={props.e.art ?? "z-fragezeichen"} />}
    value={money(props.e.amount)} under={props.e.mine ? `Anteil ${money(props.e.mine)}` : "nicht dabei"}
    onClick={props.e.booking ? () => open({ kind: "booking", id: props.e.booking! }) : undefined}
  />
);
const SettledRow = (props: { s: Settlement }) => <Row name={givenLine(props.s)} sub={shortDay(props.s.day)} tile={<Who id={isMe(props.s.from) ? props.s.to : props.s.from} />} value={money(props.s.amount)} onClick={() => open({ kind: "settled", id: props.s.id })} />;

const MONTHS = 3;
export function PotPage() {
  createEffect(() => { if (!state.pot) go("uebersicht"); });
  const [count, setCount] = createSignal(MONTHS);
  const settled = () => state.pot?.settlements ?? [];
  const months = createMemo(() => new Map(byMonth().map((m) => [m.month, m])));
  return (
    <Show when={months().size || settled().length || transfers().length} fallback={<div class="blank glim-hue"><Portrait art={ART} /><h2>Was teilt ihr euch?</h2><p class="said">Öffne eine Buchung, die du bezahlt hast, und tipp auf „Für alle“. Hier steht dann, wer wem wie viel gibt.</p><Action label="Zu den Buchungen" glyph="IconViewList" main onClick={() => go("buchungen")} /></div>}>
      <div class="grid two">
        <div class="stack gap">
          <Show when={owes()} fallback={<div class="blank glim-hue"><Portrait art="n-handschlag" /><h2>Alles ausgeglichen</h2><p class="said">{transfers().length ? "Bei dir ist gerade nichts offen." : "Gerade schuldet keiner dem anderen etwas."}</p></div>}>
            <Hero label={owes() > 0 ? "Du bekommst" : "Du schuldest"} value={Math.abs(owes())} format={money}><span class="hero-line">{withWhom()}</span></Hero>
          </Show>
          <Show when={transfers().length}>
            <Card title="Wer gibt wem" hint="Alles, was ihr füreinander bezahlt habt, ist hier gegeneinander aufgerechnet. So müsst ihr möglichst wenig überweisen." hueIndex={4}>
              <div class="rows"><For each={inOrder()}>{(t) => <TransferRow t={t} />}</For></div>
            </Card>
          </Show>
        </div>
        <div class="stack gap">
          <Show when={months().size}>
            <Card title="Gemeinsame Ausgaben" hueIndex={5}>
              <For each={[...months().keys()].slice(0, count())}>{(m) => <div class="potmonth"><h3 class="month"><span>{farMonth(m)}</span><span class="glim-num">{money(months().get(m)?.sum ?? 0)}</span></h3><div class="rows"><For each={months().get(m)?.list}>{(e) => <ExpenseRow e={e} />}</For></div></div>}</For>
              <Show when={months().size > count()}><Action label="Ältere anzeigen" glyph="IconMoveDown" wide onClick={() => setCount(count() + MONTHS)} /></Show>
            </Card>
          </Show>
          <Show when={settled().length}>
            <Card title="Beglichen" hueIndex={3}><Limited items={settled()} all="Alle anzeigen" render={(s) => <SettledRow s={s} />} /></Card>
          </Show>
        </div>
      </div>
    </Show>
  );
}

const NONE = "";
export function SettleWindow(props: { from: string; to: string }) {
  const { from, to } = untrack(() => props);
  const transfer = () => transfers().find((t) => t.from === from && t.to === to);
  const start = untrack(transfer);
  closeWithout(transfer);
  const offers = untrack(() => (start ? arrived(start).slice(0, 3) : []));
  const { busy, run } = useBusy();
  const fits = offers.find((b) => b.amount === start!.amount);
  const [picked, setPicked] = createSignal(fits?.id ?? NONE);
  const [text, setText] = createSignal(asTyped(start?.amount ?? 0));
  const n = () => toNumber(text());
  const most = () => transfer()?.amount ?? 0;
  const pick = (id: string) => { setPicked(id); setText(asTyped(offers.find((b) => b.id === id)?.amount ?? most())); };
  const save = () => run(async () => {
    const amount = n();
    if (!(await tell({ do: "settle", from, to, amount, booking: picked() || undefined }))) return;
    close();
    say(`${money(amount)} sind beglichen.`);
  });
  return (
    <SheetFrame title={givenLine({ from, to, amount: 0 })} foot={saveFoot("Beglichen", save, () => busy() || !(n() > 0) || n() > most(), "IconCheck")}>
      <div class="stack">
        <AmountInput label="Betrag" value={text()} onChange={setText} />
        <p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{n() > most() ? `Offen sind nur ${money(most())}.` : n() < most() ? `Offen sind ${money(most())}` : "Damit seid ihr quitt"}</p>
        <Show when={offers.length} fallback={<Show when={isMe(from)}><p class="from center">Deine Überweisung zählt wie gewohnt als Ausgabe.</p></Show>}>
          <div class="labelled">
            <span class="cap">Kam das Geld mit einer dieser Buchungen?</span>
            <Options label="Buchung" value={picked()} onChange={pick} items={[...offers.map((b) => ({ id: b.id, name: b.name, sub: `${shortDay(b.day)}, ${accountName(b.account)}`, end: money(b.amount) })), { id: NONE, name: "Keine davon", sub: "Etwa bei Bargeld" }]} />
          </div>
          <p class="from">Die Buchung zählt dann nicht als Einnahme.</p>
        </Show>
      </div>
    </SheetFrame>
  );
}

export function SettledWindow(props: { id: string }) {
  const settlement = () => state.pot?.settlements.find((s) => s.id === props.id);
  closeWithout(settlement);
  const { busy, run } = useBusy();
  const undo = () => run(async () => {
    if (!(await tell({ do: "unsettle", id: props.id }))) return;
    close();
    say("Der Betrag ist wieder offen.");
  });
  const tie = (b: Booking) => run(async () => { if (await tell({ do: "settledWith", id: props.id, booking: b.id })) say(`${b.name} zählt nicht mehr als Einnahme.`); });
  return (
    <Show when={settlement()}>
      {(s) => {
        const tied = () => bookingOf(s().booking ?? "");
        const offers = () => (s().booking ? [] : arrived(s()).filter((b) => b.amount === s().amount).slice(0, 3));
        return (
          <SheetFrame title={givenLine(s())} foot={<><Action label="Zurücknehmen" ask="Wirklich zurücknehmen?" glyph="IconUndo" class="away" disabled={busy()} onClick={undo} /><Shut /></>}>
            <div class="stack">
              <div class="head"><p class="big glim-num">{money(s().amount)}</p><p class="quiet">{shortDay(s().day)}</p></div>
              <Show when={tied()}>{(b) => <div class="rows"><Row name={b().name} sub="Zählt nicht als Einnahme" tile={<BookingTile b={b()} />} onClick={() => open({ kind: "booking", id: b().id })} /></div>}</Show>
              <Show when={offers().length}>
                <div class="labelled"><span class="cap">Kam das Geld mit dieser Buchung?</span><div class="rows"><For each={offers()}>{(b) => <Row name={b.name} sub={`${shortDay(b.day)}, ${accountName(b.account)}`} tile={<BookingTile b={b} />} end={<Action label="Ja" glyph="IconCheck" disabled={busy()} onClick={() => tie(b)} />} />}</For></div></div>
                <p class="from">Sie zählt dann nicht als Einnahme.</p>
              </Show>
            </div>
          </SheetFrame>
        );
      }}
    </Show>
  );
}

/** What is still open with somebody who is about to be removed. */
export const OpenSums = (props: { id: string }) => (
  <Show when={transfers().filter((t) => isAbout(t, props.id)).length}>
    <div class="note warn"><p>In der gemeinsamen Kasse ist noch etwas offen. Das verfällt, wenn du {nameFor(props.id)} entfernst.</p><For each={transfers().filter((t) => isAbout(t, props.id))}>{(t) => <p>{giveLine(t)} noch <b class="glim-num">{money(t.amount)}</b>.</p>}</For></div>
  </Show>
);
