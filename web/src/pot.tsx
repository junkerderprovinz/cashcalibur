import { For, Show, createEffect, createMemo, createSignal, untrack, type Accessor } from "solid-js";
import { Card, Toggle } from "@glimstone/solid";
import { useBusy } from "./busy.ts";
import type { Booking, Contract, Expense, Portion, Settlement, Transfer } from "./data.ts";
import { Face } from "./face.tsx";
import { AmountInput, Options, amountOnly } from "./fields.tsx";
import { asTyped, currencySign, farMonth, money, shortDay, toNumber } from "./format.ts";
import { filled, plural, t } from "./i18n.ts";
import { arrived, byMonth, giveLine, givenLine, inOrder, isAbout, isEven, members, nameFor, owes, shareOut, standingLine, transfers, withWhom, wordingOf } from "./pot.ts";
import { over } from "./rhythm.ts";
import { state } from "./state.ts";
import { bookingOf, close, closeWithout, held, isMine, kindOf, nameOfBooking, open, say, sayDone, stillPaid, tell, tellConfirmed } from "./store.ts";
import { Portrait } from "./things.tsx";
import { Action, BookingTile, Cap, Hero, Limited, Row, SheetFrame, Shut, Tile, accountName, go, saveFoot, useWidth, type FrameParts } from "./ui.tsx";

const ART = "z-hand";
const Who = (props: { id: string }) => <Face p={state.people.find((p) => p.id === props.id)} name={nameFor(props.id)} />;
const people = (n: number) => plural(n, "1 person", "{n} people");
const isMe = (id: string) => id === state.person.id;

const expenseOf = (b: Booking) => state.pot?.expenses.find((e) => e.booking === b.id && e.with);
/** Whether the user has paid this themselves, so that they can share it. */
const isShareable = (b: Booking) => !!state.pot && b.amount < 0 && !b.route && !b.fix && !kindOf(b.category) && state.accounts.some((a) => a.id === b.account && isMine(a)) && (stillPaid(b) > 0 || !!expenseOf(b));
/** Only whoever holds the account it is paid from can share a contract, and only while there is a debit to come. */
const isShareableContract = (c: Contract) => !!state.pot && !over(c) && (!c.account || state.accounts.some((a) => a.id === c.account && isMine(a)));
function sharedLine(portions: Portion[] | undefined) {
  if (!portions) return t("Off");
  const parts = portions.map((p) => p.amount);
  const mine = portions.find((p) => isMe(p.person))?.amount;
  return `${people(parts.length)}, ${isEven(parts) ? t("{sum} each", { sum: money(Math.min(...parts)) }) : mine ? t("you pay {sum}", { sum: money(mine) }) : t("you pay nothing")}`;
}
export const PotRow = (props: { b: Booking; onClick: () => void }) => <Show when={isShareable(props.b)}><Row class="at-pot" name={t("For everyone")} sub={sharedLine(expenseOf(props.b)?.with)} tile={<Tile art={ART} />} onClick={() => props.onClick()} /></Show>;
export const ContractPotRow = (props: { c: Contract }) => <Show when={isShareableContract(props.c)}><div class="rows"><Row class="at-pot" name={t("For everyone")} sub={sharedLine(props.c.with)} tile={<Tile art={ART} />} onClick={() => open({ kind: "shared", id: props.c.name })} /></div></Show>;

/** The step in a booking's window that says who bears it. */
export function potStep(b: Accessor<Booking>, done: () => void): FrameParts {
  return portionParts({
    before: expenseOf(b())?.with, sum: () => stillPaid(b()), turn: Number(b().id), leave: done,
    said: () => (stillPaid(b()) === -b().amount ? t("This is how you split the amount") : t("This much is left after the refund")),
    save: async (chosen) => {
      if (!(await tellConfirmed({ do: "putCommon", id: b().id, with: chosen }))) return;
      done();
      say(t("{name} is split between {people}.", { name: nameOfBooking(b()), people: people(chosen.length) }));
    },
    undo: async () => {
      if (!(await tell({ do: "deleteCommon", id: b().id }))) return;
      done();
      sayDone(t("{name} counts fully as yours again.", { name: nameOfBooking(b()) }));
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
    said: () => t("This is how you split every debit"),
    note: t("This applies from the next debit on. To change a single month, open its transaction."),
    save: async (chosen) => {
      if (!(await tellConfirmed({ do: "putCommonContract", name, with: chosen }))) return;
      leave();
      say(t("{name} will be split between {people} from the next debit on.", { name, people: people(chosen.length) }));
    },
    undo: async () => {
      if (!(await tell({ do: "deleteCommonContract", name }))) return;
      leave();
      sayDone(t("From the next debit on, you pay {name} on your own again.", { name }));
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
function portionParts({ before, sum, turn: first, said: heading, note, leave, save, undo }: Splitting): FrameParts {
  const { busy, run } = useBusy();
  const everybody = members();
  const uneven = before && !isEven(before.map((p) => p.amount));
  const [on, setOn] = createSignal((before ?? everybody.map((p) => ({ person: p.id }))).map((p) => p.person));
  const [typed, setTyped] = createSignal<[person: string, text: string][]>(uneven ? before.map((p) => [p.person, asTyped(p.amount)]) : []);
  const among = () => everybody.map((p) => p.id).filter((id) => on().includes(id));
  const split = createMemo(() => shareOut(sum(), among(), typed().map(([id, text]) => [id, toNumber(text) || 0]), first));
  const others = (id: string) => typed().filter(([person]) => person !== id);
  const turn = (id: string) => { setTyped(others(id)); setOn(on().includes(id) ? on().filter((x) => x !== id) : [...on(), id]); };
  const chosen = () => {
    const parts = among().map((person) => ({ person, amount: split().parts[person] }));
    return isEven(parts.map((p) => p.amount)) ? parts.map(({ person }) => ({ person })) : parts.filter((p) => p.amount > 0);
  };
  const alone = () => chosen().every((p) => isMe(p.person));
  const said = () => (split().left < 0 ? t("That is {sum} too much.", { sum: money(-split().left) }) : alone() ? t("Switch on someone else, then you can split it.") : split().left > 0 ? t("{sum} is still missing.", { sum: money(split().left) }) : t("That adds up exactly."));
  const type = (id: string, field: HTMLInputElement) => {
    field.value = amountOnly(field.value);
    setTyped([...others(id), [id, field.value]]);
  };
  /** A field that is left empty goes back to an even part. */
  const settle = (id: string) => { if (typed().some(([person, text]) => person === id && !text.trim())) setTyped(others(id)); };
  /** The latest amount keeps what was typed, the others show what they come to. */
  const shown = (id: string) => (typed().at(-1)?.[0] === id ? typed().at(-1)![1] : asTyped(split().parts[id]));
  return {
    title: t("For everyone"), at: "pot", back: leave,
    foot: (
      <>
        <Show when={before}><Action label={t("Stop sharing")} glyph="IconUndo" class="away" disabled={busy()} onClick={() => run(undo)} /></Show>
        <Action label={t("Cancel")} glyph="IconClose" onClick={leave} />
        <Action label={before ? t("Save") : t("Split|with people")} glyph={before ? "IconSave" : "IconCheck"} main disabled={busy() || alone() || split().left !== 0} onClick={() => run(() => save(chosen()))} />
      </>
    ),
    body: (
      <div class="stack">
        <div class="head"><p class="big glim-num">{money(sum())}</p><p class="quiet">{heading()}</p></div>
        <div class="rows">
          <For each={everybody}>
            {(p) => (
              <div class="row share">
                <Who id={p.id} /><span class="tx"><span class="nm">{nameFor(p.id)}</span></span>
                <Show when={on().includes(p.id)}>
                  <label class="field"><input class="glim-num" aria-label={t("{name}, share in {sign}", { name: nameFor(p.id), sign: currencySign() })} autocomplete="off" inputMode="decimal" value={shown(p.id)} onInput={(e) => type(p.id, e.currentTarget)} onBlur={() => settle(p.id)} /><span aria-hidden="true">{currencySign()}</span></label>
                </Show>
                <Toggle label={t("Include {name}", { name: nameFor(p.id) })} hideLabel checked={on().includes(p.id)} onChange={() => turn(p.id)} />
              </div>
            )}
          </For>
        </div>
        <p class={split().left < 0 ? "note warn" : "quiet center"} role={split().left < 0 ? "alert" : "status"}>{said()}</p>
        <Show when={note}><p class="from">{note}</p></Show>
      </div>
    ),
  };
}

export const PotCard = () => (
  <Card title={t("Shared pot")} hueIndex={4}>
    <div class="rows"><Row name={standingLine()} sub={owes() ? withWhom() : state.pot?.expenses.length ? undefined : t("You haven't shared anything yet")} tile={<Tile art={ART} />} onClick={() => go("kasse")} /></div>
  </Card>
);

const TransferRow = (props: { t: Transfer }) => (
  <Row
    name={giveLine(props.t)} sub={money(props.t.amount)} tile={<Who id={isMe(props.t.from) ? props.t.to : props.t.from} />}
    end={<Show when={isAbout(props.t, state.person.id)}><Action label={t("Settled")} glyph="IconCheck" onClick={() => open({ kind: "settle", from: props.t.from, to: props.t.to })} /></Show>}
  />
);
const ExpenseRow = (props: { e: Expense }) => (
  <Row
    name={props.e.name} sub={`${nameFor(props.e.payer)}, ${shortDay(props.e.day)}`} tile={<Tile art={props.e.art ?? "z-fragezeichen"} />}
    value={money(props.e.amount)} under={props.e.mine ? t("your share {sum}", { sum: money(props.e.mine) }) : t("not included")}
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
    <Show when={months().size || settled().length || transfers().length} fallback={<div class="blank glim-hue"><Portrait art={ART} /><h2>{t("What do you share?")}</h2><p class="said">{t("Open a transaction you paid for and tap “For everyone”. This page then shows who owes whom how much.")}</p><Action label={t("Go to transactions")} glyph="IconViewList" main onClick={() => go("buchungen")} /></div>}>
      <div class="grid two">
        <div class="stack gap">
          <Show when={owes()} fallback={<div class="blank glim-hue"><Portrait art="n-handschlag" /><h2>{t("All settled up")}</h2><p class="said">{transfers().length ? t("There is nothing open for you right now.") : t("Nobody owes anyone anything right now.")}</p></div>}>
            <Hero label={owes() > 0 ? t("You are owed") : t("You owe")} value={Math.abs(owes())} format={money}><span class="hero-line">{withWhom()}</span></Hero>
          </Show>
          <Show when={transfers().length}>
            <Card title={t("Who owes whom")} hint={t("Everything you have paid for each other is balanced out here. That way you need as few transfers as possible.")} hueIndex={4}>
              <div class="rows"><For each={inOrder()}>{(x) => <TransferRow t={x} />}</For></div>
            </Card>
          </Show>
        </div>
        <div class="stack gap">
          <Show when={months().size}>
            <Card title={t("Shared expenses")} hueIndex={5}>
              <For each={[...months().keys()].slice(0, count())}>{(m) => <div class="potmonth"><h3 class="month"><span>{farMonth(m)}</span><span class="glim-num">{money(months().get(m)?.sum ?? 0)}</span></h3><div class="rows"><For each={months().get(m)?.list}>{(e) => <ExpenseRow e={e} />}</For></div></div>}</For>
              <Show when={months().size > count()}><Action label={t("Show older")} glyph="IconMoveDown" wide onClick={() => setCount(count() + MONTHS)} /></Show>
            </Card>
          </Show>
          <Show when={settled().length}>
            <Card title={t("Settled")} hueIndex={3}><Limited items={settled()} all={t("Show all")} render={(s) => <SettledRow s={s} />} /></Card>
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
    say(t("{sum} is settled.", { sum: money(amount) }));
  });
  return (
    <SheetFrame title={givenLine({ from, to, amount: 0 })} hint={!offers.length && isMe(from) ? t("Your transfer counts as an expense as usual.") : undefined} foot={saveFoot(t("Settled"), save, () => busy() || !(n() > 0) || n() > most(), "IconCheck")}>
      <div class="stack">
        <AmountInput label={t("Amount")} value={text()} onChange={setText} />
        <p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{n() > most() ? t("Only {sum} is open.", { sum: money(most()) }) : n() < most() ? t("{sum} is open", { sum: money(most()) }) : t("That makes you even")}</p>
        <Show when={offers.length}>
          <div class="labelled">
            <Cap hint={t("The transaction then doesn't count as income.")}>{t("Did the money come in with one of these transactions?")}</Cap>
            <Options label={t("Transaction")} value={picked()} onChange={pick} items={[...offers.map((b) => ({ id: b.id, name: b.name, sub: `${shortDay(b.day)}, ${accountName(b.account)}`, end: money(b.amount) })), { id: NONE, name: t("None of these|transactions"), sub: t("If it was cash, for example") }]} />
          </div>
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
    sayDone(t("The amount is open again."));
  });
  const tie = (b: Booking) => run(async () => { if (await tell({ do: "settledWith", id: props.id, booking: b.id })) say(t("{name} no longer counts as income.", { name: b.name })); });
  return (
    <Show when={settlement()}>
      {(s) => {
        const tied = () => bookingOf(s().booking ?? "");
        const offers = () => (s().booking ? [] : arrived(s()).filter((b) => b.amount === s().amount).slice(0, 3));
        return (
          <SheetFrame title={givenLine(s())} foot={<><Action label={t("Take back")} ask={t("Really take back?")} glyph="IconUndo" class="away" disabled={busy()} onClick={undo} /><Shut /></>}>
            <div class="stack">
              <div class="head"><p class="big glim-num">{money(s().amount)}</p><p class="quiet">{shortDay(s().day)}</p></div>
              <Show when={tied()}>{(b) => <div class="rows"><Row name={b().name} sub={t("Doesn't count as income")} tile={<BookingTile b={b()} />} onClick={() => open({ kind: "booking", id: b().id })} /></div>}</Show>
              <Show when={offers().length}>
                <div class="labelled"><Cap hint={t("It then doesn't count as income.")}>{t("Did the money come in with this transaction?")}</Cap><div class="rows"><For each={offers()}>{(b) => <Row name={b.name} sub={`${shortDay(b.day)}, ${accountName(b.account)}`} tile={<BookingTile b={b} />} end={<Action label={t("Yes")} glyph="IconCheck" disabled={busy()} onClick={() => tie(b)} />} />}</For></div></div>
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
    <div class="note warn"><p>{t("Something is still open in the shared pot. It is lost if you remove {name}.", { name: nameFor(props.id) })}</p><For each={transfers().filter((t) => isAbout(t, props.id))}>{(x) => <p>{filled(wordingOf(x, "You still owe {to} {sum}.", "{from} still owes you {sum}.", "{from} still owes {to} {sum}."), { from: nameFor(x.from), to: nameFor(x.to), sum: <b class="glim-num">{money(x.amount)}</b> })}</p>}</For></div>
  </Show>
);
