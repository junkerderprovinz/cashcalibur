import { For, Show, createMemo, createSignal, onMount, type Accessor } from "solid-js";
import { createStore } from "solid-js/store";
import { useBusy } from "./busy.ts";
import { CategoryPick } from "./categories.tsx";
import { between, crossingOf, question, settleCrossing, transferTo } from "./crossings.ts";
import type { Booking, Crossing } from "./data.ts";
import { amountOnly } from "./fields.tsx";
import { currencySign, foreign, hasAmount, longDay, money, shortDay, signed, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { named, t } from "./i18n.ts";
import type { Place } from "./state.ts";
import { backFor, bookingOf, canBeRefund, linkRefund, nameOfBooking, open, purchasesFor, refundIdea, refundsFor, routeOf, sayDone, stillPaid, tell } from "./store.ts";
import { bothNames } from "./stored-names.ts";
import { Action, BookingTile, CategoryTile, Limited, Row, Switch, Tile, accountName, type FrameParts } from "./ui.tsx";

const whereOf = (b: Booking) => `${longDay(b.day)}, ${routeOf(b) ?? named(accountName(b.account))}`;
export const Amount = (props: { b: Booking }) => (
  <div class="head"><p class="big glim-num">{signed(props.b.amount)}</p><p class="quiet">{props.b.raw === undefined ? whereOf(props.b) : t("{where}, originally {amount}", { where: whereOf(props.b), amount: foreign(props.b.raw, props.b.currency!) })}</p></div>
);

interface Part extends Place { key: number; text: string }
const cents = (n: number) => Math.round(n * 100) / 100;

function PartField(props: { p: Part; focus: boolean; onType: (text: string) => void; onPick: () => void; onDrop: () => void }) {
  let input!: HTMLInputElement;
  const name = () => named(props.p.sub ?? props.p.category);
  const type = () => { input.value = amountOnly(input.value); props.onType(input.value); };
  onMount(() => { if (props.focus) input.focus(); });
  return (
    <div class="subfield part">
      <button type="button" class="subart" aria-label={t("Change {name}", { name: name() })} title={t("Change category")} onClick={() => props.onPick()}><CategoryTile name={props.p.category} sub={props.p.sub} /></button>
      <label class="field"><input ref={input} aria-label={t("Amount for {name}", { name: name() })} autocomplete="off" inputMode="decimal" placeholder={t("{name}, in {currency}", { name: name(), currency: currencySign() })} value={props.p.text} onInput={type} /><Show when={props.p.text}><span class="tail" aria-hidden="true">{name()}</span></Show></label>
      <button type="button" class="icon boxed" aria-label={t("Remove {name}", { name: name() })} title={t("Remove")} onClick={() => props.onDrop()}><Glyph name="IconTrash" size={18} /></button>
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
    sayDone(t("{name} is now split into {n} parts.", { name, n: given.length + 1 }));
  });

  const choosing = (): FrameParts => {
    const back = () => (parts.length ? setTarget(null) : leave());
    return { at: "split-pick", back, foot: <Action label={t("Back")} glyph="IconBack" onClick={back} />, body: (
      <div class="stack">
        <p class="said">{t("What else is in the {amount}?", { amount: money(-b().amount) })}</p>
        <CategoryPick value={null} onPick={pick} />
      </div>
    ) };
  };
  const dividing = (): FrameParts => ({ at: "split", back: leave, body: (
    <div class="stack">
      <div class="head"><p class="big glim-num">{money(-b().amount)}</p><p class="quiet">{t("How the amount is split")}</p></div>
      <div class="rows">
        <Row name={named(b().sub ?? b().category ?? "Ohne Kategorie")} sub={t("The rest")} tile={<CategoryTile name={b().category} sub={b().sub} />} value={<span class={rest() > 0 ? undefined : "over"}>{money(rest())}</span>} />
      </div>
      <For each={parts}>{(p, i) => <PartField p={p} focus={i() === parts.length - 1} onType={(text) => setParts((x) => x.key === p.key, "text", text)} onPick={() => setTarget(p.key)} onDrop={() => setParts(parts.filter((x) => x.key !== p.key))} />}</For>
      <Show when={rest() <= 0}><p class="note warn" role="alert">{t("The parts already come to {amount}. A little has to be left over.", { amount: money(-b().amount - rest()) })}</p></Show>
      <Action label={t("Another part")} glyph="IconAdd" wide onClick={() => setTarget("new")} />
    </div>
  ), foot: (
    <>
      <Action label={t("Cancel")} glyph="IconClose" onClick={leave} />
      <Action label={t("Split")} glyph="IconCheck" main disabled={busy() || !parts.length || rest() <= 0 || sums().some((n) => !(n > 0))} onClick={divide} />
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
    const list = createMemo(() => fitting().filter((x) => !q() || [x.name, ...bothNames(x.sub), ...bothNames(x.category)].join(" ").toLowerCase().includes(q()) || hasAmount(q(), x.amount)));
    const link = (x: Booking) => { if (!busy()) void run(async () => { if (await (back() ? linkRefund(b().id, x.id) : linkRefund(x.id, b().id))) leave(); }); };
    return { title: t("Choose a transaction"), at: "link", back: leave, foot: <Action label={t("Back")} glyph="IconBack" onClick={leave} />, body: (
      <div class="stack">
        <p class="said">{back() ? t("What is the {amount} for? It is enough if only part of it came back.", { amount: money(b().amount) }) : t("Which money belongs to {name}? It is enough if only part of it came back.", { name: nameOfBooking(b()) })}</p>
        <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={back() ? t("Search for a purchase") : t("Search for money that came in")} placeholder={back() ? t("Name or amount of the purchase") : t("Name or amount")} value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
        <Show when={q() || " "} keyed>
          {(_) => <Limited items={list()} first={6} all={t("Show all")} render={(x) => <Row name={nameOfBooking(x)} sub={shortDay(x.day)} tile={<BookingTile b={x} />} value={money(Math.abs(x.amount))} under={back() && stillPaid(x) !== -x.amount ? t("{amount} left", { amount: money(stillPaid(x)) }) : undefined} onClick={() => link(x)} />} />}
        </Show>
        <Show when={!list().length}><p class="nothing">{q() ? t("Nothing found for “{text}”.", { text: find().trim() }) : back() ? t("No purchase fits this.") : t("No money that could fit has come in since then.")}</p></Show>
      </div>
    ) };
  };
}

/** Asks whether payments onto an account that somebody else holds are spending or transfers. */
export function CrossingAsk(props: { c: Crossing }) {
  const { busy, run } = useBusy();
  const say = (moves: boolean) => run(() => settleCrossing(props.c, moves));
  return <Row name={between(props.c)} sub={question(props.c)} tile={<Tile art="tausch" />} below={<span class="answers"><Action label={t("Expense")} glyph="IconReceipt" disabled={busy()} onClick={() => say(false)} /><Action label={t("Transfer")} glyph="IconSync" disabled={busy()} onClick={() => say(true)} /></span>} />;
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
  const unlink = () => run(async () => { if (await tell({ do: "unlinkRefund", id: props.b.id })) sayDone(t("The refund is a transaction of its own again.")); });
  const join = () => {
    if (busy()) return;
    const name = nameOfBooking(props.b);
    const { id, sum } = props.b.split!;
    void run(async () => {
      if (!(await tell({ do: "join", id }))) return;
      open({ kind: "booking", id });
      sayDone(t("{name} is back at {amount}.", { name, amount: money(-sum) }));
    });
  };
  return (
    <>
      <Show when={back().length}><p class="note ok">{stillPaid(props.b) > 0 ? t("That leaves {amount} you paid yourself.", { amount: money(stillPaid(props.b)) }) : t("You got everything back.")}</p></Show>
      <Show when={back().length || canBeRefund(props.b) || spent()}>
        <div class="rows">
          <Show when={bought()}>{(p) => <Row name={t("For {name}", { name: nameOfBooking(p()) })} sub={`${shortDay(p().day)}, ${money(-p().amount)}`} tile={<Tile art="tausch" />} end={<Action label={t("Unlink")} glyph="IconUnlink" disabled={busy()} onClick={unlink} />} />}</Show>
          <Show when={idea()}>{(p) => <Row name={t("For the purchase on {day}?", { day: shortDay(p().day) })} sub={`${p().name}, ${money(-p().amount)}`} tile={<Tile art="tausch" />} end={<Action label={t("Yes")} glyph="IconCheck" disabled={busy()} onClick={() => run(() => linkRefund(props.b.id, p().id))} />} />}</Show>
          <Show when={canBeRefund(props.b) && !bought()}><Row name={t("Count as a refund")} sub={t("Choose a transaction")} tile={<Tile art="tausch" />} onClick={() => props.onLink()} /></Show>
          <For each={back()}>{(r) => <Row name={t("Got {amount} back", { amount: money(r.amount) })} sub={`${r.name}, ${shortDay(r.day)}`} tile={<Tile art="tausch" />} onClick={() => open({ kind: "booking", id: r.id })} />}</For>
          <Show when={spent()}>
            <Show when={!props.b.contract && refundsFor(props.b).length}><Row name={t("Got money back?")} sub={t("Choose a transaction")} tile={<Tile art="tausch" />} onClick={() => props.onLink()} /></Show>
            <Show when={props.b.split} fallback={<Row name={t("Split")} sub={t("Across several categories")} tile={<Tile art="h-puzzle" />} onClick={() => props.onSplit()} />}>
              {(split) => <Row name={t("Join the parts again")} sub={t("Part of {amount}", { amount: money(-split().sum) })} tile={<Tile art="h-puzzle" />} onClick={join} />}
            </Show>
          </Show>
        </div>
      </Show>
    </>
  );
}
