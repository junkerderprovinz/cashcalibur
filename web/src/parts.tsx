import { For, Show, createMemo, createSignal, onMount, type Accessor } from "solid-js";
import { createStore } from "solid-js/store";
import { useBusy } from "./busy.ts";
import { CategoryPick } from "./categories.tsx";
import { between, crossingOf, question, settleCrossing, transferTo } from "./crossings.ts";
import type { Booking, Crossing } from "./data.ts";
import { amountOnly } from "./fields.tsx";
import { currencySign, foreign, hasAmount, longDay, money, shortDay, signed, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import type { Place } from "./state.ts";
import { backFor, bookingOf, canBeRefund, linkRefund, nameOfBooking, open, purchasesFor, refundIdea, refundsFor, routeOf, sayDone, stillPaid, tell } from "./store.ts";
import { Action, BookingTile, CategoryTile, Limited, Row, Switch, Tile, accountName, type FrameParts } from "./ui.tsx";

export const Amount = (props: { b: Booking }) => (
  <div class="head"><p class="big glim-num">{signed(props.b.amount)}</p><p class="quiet">{longDay(props.b.day)}, {routeOf(props.b) ?? accountName(props.b.account)}{props.b.raw !== undefined && `, ursprünglich ${foreign(props.b.raw, props.b.currency!)}`}</p></div>
);

interface Part extends Place { key: number; text: string }
const cents = (n: number) => Math.round(n * 100) / 100;

function PartField(props: { p: Part; focus: boolean; onType: (text: string) => void; onPick: () => void; onDrop: () => void }) {
  let input!: HTMLInputElement;
  const name = () => props.p.sub ?? props.p.category;
  const type = () => { input.value = amountOnly(input.value); props.onType(input.value); };
  onMount(() => { if (props.focus) input.focus(); });
  return (
    <div class="subfield part">
      <button type="button" class="subart" aria-label={`${name()} ändern`} title="Kategorie ändern" onClick={() => props.onPick()}><CategoryTile name={props.p.category} sub={props.p.sub} /></button>
      <label class="field"><input ref={input} aria-label={`Betrag für ${name()}`} autocomplete="off" inputMode="decimal" placeholder={`${name()}, in ${currencySign()}`} value={props.p.text} onInput={type} /><Show when={props.p.text}><span class="tail" aria-hidden="true">{name()}</span></Show></label>
      <button type="button" class="icon boxed" aria-label={`${name()} entfernen`} title="Entfernen" onClick={() => props.onDrop()}><Glyph name="IconTrash" size={18} /></button>
    </div>
  );
}

/** One booking for several things, such as a shop that sells both food and clothes. */
export function useSplit(b: Accessor<Booking>, done: () => void) {
  const [parts, setParts] = createStore<Part[]>([]);
  const [target, setTarget] = createSignal<number | "new" | null>("new");
  const { busy, run } = useBusy();
  const sums = () => parts.map((p) => toNumber(p.text || "0") || 0);
  const rest = () => cents(-b().amount - sums().reduce((s, n) => s + n, 0));
  const leave = () => { setParts([]); setTarget("new"); done(); };
  const pick = ({ category, sub }: Place) => {
    if (target() === "new") setParts(parts.length, { category, sub, key: Date.now(), text: "" });
    else setParts((p) => p.key === target(), { category, sub });
    setTarget(null);
  };
  const divide = () => run(async () => {
    const [name, given] = [nameOfBooking(b()), parts.map((p, i) => ({ category: p.category, sub: p.sub, amount: sums()[i] }))];
    if (!(await tell({ do: "split", id: b().id, parts: given }))) return;
    leave();
    sayDone(`${name} ist auf ${given.length + 1} Teile verteilt.`);
  });

  const choosing = (): FrameParts => {
    const back = () => (parts.length ? setTarget(null) : leave());
    return { at: "split-pick", back, foot: <Action label="Zurück" glyph="IconBack" onClick={back} />, body: (
      <div class="stack">
        <p class="said">Was steckt noch in den {money(-b().amount)}?</p>
        <CategoryPick value={null} onPick={pick} />
      </div>
    ) };
  };
  const dividing = (): FrameParts => ({ at: "split", back: leave, body: (
    <div class="stack">
      <div class="head"><p class="big glim-num">{money(-b().amount)}</p><p class="quiet">So teilt sich der Betrag auf</p></div>
      <div class="rows">
        <Row name={b().sub ?? b().category ?? "Ohne Kategorie"} sub="Rest" tile={<CategoryTile name={b().category} sub={b().sub} />} value={<span class={rest() > 0 ? undefined : "over"}>{money(rest())}</span>} />
      </div>
      <For each={parts}>{(p, i) => <PartField p={p} focus={i() === parts.length - 1} onType={(text) => setParts((x) => x.key === p.key, "text", text)} onPick={() => setTarget(p.key)} onDrop={() => setParts(parts.filter((x) => x.key !== p.key))} />}</For>
      <Show when={rest() <= 0}><p class="note warn" role="alert">Die Teile ergeben zusammen schon {money(-b().amount - rest())}. Ein kleiner Rest muss übrig bleiben.</p></Show>
      <Action label="Noch ein Teil" glyph="IconAdd" wide onClick={() => setTarget("new")} />
    </div>
  ), foot: (
    <>
      <Action label="Abbrechen" glyph="IconClose" onClick={leave} />
      <Action label="Aufteilen" glyph="IconCheck" main disabled={busy() || !parts.length || rest() <= 0 || sums().some((n) => !(n > 0))} onClick={divide} />
    </>
  ) });
  return { at: () => (target() === null ? "split" : "split-pick"), parts: () => (target() === null ? dividing() : choosing()) };
}

/** Ties money that came back to what was bought, from either end. */
export function useLink(b: Accessor<Booking>, done: () => void) {
  const [find, setFind] = createSignal("");
  const { busy, run } = useBusy();
  const leave = () => { setFind(""); done(); };
  return (): FrameParts => {
    const back = () => b().amount > 0;
    const q = () => find().trim().toLowerCase();
    const fitting = createMemo(() => (back() ? purchasesFor(b()) : refundsFor(b())));
    const list = createMemo(() => fitting().filter((x) => !q() || `${x.name} ${x.sub ?? ""} ${x.category ?? ""}`.toLowerCase().includes(q()) || hasAmount(q(), x.amount)));
    const link = (x: Booking) => { if (!busy()) void run(async () => { if (await (back() ? linkRefund(b().id, x.id) : linkRefund(x.id, b().id))) leave(); }); };
    return { title: "Buchung auswählen", at: "link", back: leave, foot: <Action label="Zurück" glyph="IconBack" onClick={leave} />, body: (
      <div class="stack">
        <p class="said">{back() ? `Wofür sind die ${money(b().amount)}?` : `Welches Geld gehört zu ${nameOfBooking(b())}?`} Es reicht, wenn nur ein Teil zurückkam.</p>
        <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={back() ? "Einkauf suchen" : "Eingang suchen"} placeholder={back() ? "Name oder Betrag des Einkaufs" : "Name oder Betrag"} value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
        <Show when={q() || " "} keyed>
          {(_) => <Limited items={list()} first={6} all="Alle anzeigen" render={(x) => <Row name={nameOfBooking(x)} sub={shortDay(x.day)} tile={<BookingTile b={x} />} value={money(Math.abs(x.amount))} under={back() && stillPaid(x) !== -x.amount ? `noch ${money(stillPaid(x))}` : undefined} onClick={() => link(x)} />} />}
        </Show>
        <Show when={!list().length}><p class="nothing">{q() ? `Nichts gefunden zu „${find().trim()}“.` : back() ? "Dazu passt kein Einkauf." : "Seitdem kam kein Geld herein, das passen könnte."}</p></Show>
      </div>
    ) };
  };
}

/** Asks whether payments onto an account that somebody else holds are transfers. */
export function CrossingAsk(props: { c: Crossing }) {
  const { busy, run } = useBusy();
  const say = (moves: boolean) => run(() => settleCrossing(props.c, moves));
  return <Row name={between(props.c)} sub={question(props.c)} tile={<Tile art="tausch" />} end={<><button type="button" class="icon" aria-label="Nein" title="Nein" disabled={busy()} onClick={() => say(false)}><Glyph name="IconClose" size={14} /></button><Action label="Ja" glyph="IconCheck" disabled={busy()} onClick={() => say(true)} /></>} />;
}

/** The same question in the window of a booking, where the answer can be changed later. */
export const CrossingRow = (props: { b: Booking }) => (
  <Show when={crossingOf(props.b)}>
    {(c) => <Show when={c().moves !== null} fallback={<CrossingAsk c={c()} />}><Switch label={transferTo(c())} art="tausch" checked={!!c().moves} onChange={(on) => settleCrossing(c(), on)} /></Show>}
  </Show>
);

/** What a booking has to do with others: its parts, and money that came back. */
export function Ties(props: { b: Booking; onSplit: () => void; onLink: () => void }) {
  const { busy, run } = useBusy();
  const back = () => backFor(props.b.id);
  const bought = () => (props.b.refundOf ? bookingOf(props.b.refundOf) : undefined);
  const idea = createMemo(() => refundIdea(props.b));
  const spent = () => props.b.amount < 0 && !props.b.route;
  const unlink = () => run(async () => { if (await tell({ do: "unlinkRefund", id: props.b.id })) sayDone("Die Erstattung ist wieder eine eigene Buchung."); });
  const join = () => {
    if (busy()) return;
    const name = nameOfBooking(props.b);
    const { id, sum } = props.b.split!;
    void run(async () => {
      if (!(await tell({ do: "join", id }))) return;
      open({ kind: "booking", id });
      sayDone(`${name} steht wieder mit ${money(-sum)} da.`);
    });
  };
  return (
    <>
      <Show when={back().length}><p class="note ok">{stillPaid(props.b) > 0 ? `Bezahlt hast du damit noch ${money(stillPaid(props.b))}.` : "Du hast alles zurückbekommen."}</p></Show>
      <Show when={back().length || canBeRefund(props.b) || spent()}>
        <div class="rows">
          <Show when={bought()}>{(p) => <Row name={`Für ${nameOfBooking(p())}`} sub={`${shortDay(p().day)}, ${money(-p().amount)}`} tile={<Tile art="tausch" />} end={<Action label="Lösen" glyph="IconUnlink" disabled={busy()} onClick={unlink} />} />}</Show>
          <Show when={idea()}>{(p) => <Row name={`Für den Einkauf vom ${shortDay(p().day)}?`} sub={`${p().name}, ${money(-p().amount)}`} tile={<Tile art="tausch" />} end={<Action label="Ja" glyph="IconCheck" disabled={busy()} onClick={() => run(() => linkRefund(props.b.id, p().id))} />} />}</Show>
          <Show when={canBeRefund(props.b) && !bought()}><Row name="Als Erstattung verrechnen" sub="Buchung auswählen" tile={<Tile art="tausch" />} onClick={() => props.onLink()} /></Show>
          <For each={back()}>{(r) => <Row name={`${money(r.amount)} zurückbekommen`} sub={`${r.name}, ${shortDay(r.day)}`} tile={<Tile art="tausch" />} onClick={() => open({ kind: "booking", id: r.id })} />}</For>
          <Show when={spent()}>
            <Show when={!props.b.contract && refundsFor(props.b).length}><Row name="Geld zurückbekommen?" sub="Buchung auswählen" tile={<Tile art="tausch" />} onClick={() => props.onLink()} /></Show>
            <Show when={props.b.split} fallback={<Row name="Aufteilen" sub="Auf mehrere Kategorien" tile={<Tile art="h-puzzle" />} onClick={() => props.onSplit()} />}>
              {(split) => <Row name="Wieder zusammenfügen" sub={`Teil von ${money(-split().sum)}`} tile={<Tile art="h-puzzle" />} onClick={join} />}
            </Show>
          </Show>
        </div>
      </Show>
    </>
  );
}
