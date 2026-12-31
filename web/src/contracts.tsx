import { For, Show, untrack } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { useBusy } from "./busy.ts";
import { months, thisMonth, today } from "./calendar.ts";
import { PapersFields, Reminder, wayOut } from "./cancel.tsx";
import { between, perMonth, priceIn, type Booking, type Contract } from "./data.ts";
import { daysBetween, euros, farDay, farMonth, longDay, money, monthName, monthShort, shortDay } from "./format.ts";
import { tap } from "./hints.ts";
import { t } from "./i18n.ts";
import { noticeOf, sayNotice, spellMonths, termEnd } from "./notice.ts";
import { usePane } from "./pane.ts";
import { PeriodPick } from "./period-pick.tsx";
import { ContractPotRow } from "./pot.tsx";
import { hearNews } from "./push.ts";
import { RHYTHMS, dayOpen, foundRhythm, monthAfter, nextDebit, over, rhythmOf } from "./rhythm.ts";
import { state } from "./state.ts";
import { close, closeWithout, held, lastDebit, nameOfBooking, open, patchContract, placeOf, sayDone, tell } from "./store.ts";
import { Action, BookingTile, Cap, CategoryTile, Drop, Facts, Hero, Row, SheetFrame, Shut, Switch, Tile, accountName, useWidth } from "./ui.tsx";

const monthly = (c: Contract) => (c.every ?? 1) === 1;
/** The month a contract without a next debit ends in, or took its last one where nobody has cancelled it. */
const lastMonth = (c: Contract) => c.until ?? lastDebit(c.name)!.day.slice(0, 7);
/** "Every 2 months" as it stands within a sentence. */
const inside = (rhythm: string) => rhythm[0].toLowerCase() + rhythm.slice(1);
/** A debit that is more than a year away needs its year. */
const dayAhead = (day: string) => (daysBetween(today(), day) > 365 ? farDay(day) : shortDay(day));
/** The month from which the price of today counts. */
const since = (c: Contract) => monthAfter(c.before!.until, c.every);
const dearer = (c: Contract) => !!c.before && c.amount > c.before.amount && months().includes(since(c));

function PlaceTile(props: { b: Contract }) {
  const place = () => placeOf({ ...props.b, contract: props.b.id && props.b.name });
  return <CategoryTile name={place().category} sub={place().sub} />;
}

export function Contracts() {
  const width = useWidth();
  const wide = () => width() !== "phone";
  const { busy, run } = useBusy();
  const list = () => {
    const [ahead, done] = [state.contracts.filter(nextDebit), state.contracts.filter((c) => !nextDebit(c))];
    return [...ahead.sort((a, b) => nextDebit(a)!.localeCompare(nextDebit(b)!)), ...done.sort((a, b) => lastMonth(b).localeCompare(lastMonth(a)))];
  };
  const { current, pick } = usePane(list);
  const sum = () => state.contracts.filter((c) => !over(c)).reduce((s, c) => s + perMonth(c), 0);
  const when = (c: Contract) => {
    const next = nextDebit(c);
    if (!next) return c.until ? t(over(c) ? "ended in {month}" : "ends in {month}", { month: farMonth(c.until) }) : t("last debited in {month}", { month: farMonth(lastMonth(c)) });
    if (dayOpen(c)) return farMonth(next.slice(0, 7));
    return monthly(c) ? shortDay(next) : `${dayAhead(next)}, ${inside(rhythmOf(c)[1])}`;
  };
  const under = (c: Contract) => (dearer(c) ? t("got more expensive") : monthly(c) ? undefined : t("{sum} a month", { sum: euros(perMonth(c)) }));
  const decide = (name: string, take: boolean) => run(async () => {
    if (await tell({ do: take ? "takeCandidate" : "declineCandidate", name })) sayDone(take ? t("{name} is now among your contracts.", { name }) : t("Good, this stays a normal transaction."));
  });
  return (
    <div class={wide() ? "panes" : undefined}>
      <div class="stack">
        <Hero label={t("Contracts per month")} value={sum()} format={money}><span class="hero-line">{t("{sum} a year", { sum: euros(sum() * 12) })}</span></Hero>
        <Show when={state.candidates.at(0)}>
          {(c) => (
            <Card title={t("Newly spotted")} hueIndex={2}>
              <Row name={c().name} sub={t("{rhythm} since {month}", { month: monthName(c().from), rhythm: inside(rhythmOf(c())[1]) })} tile={<PlaceTile b={c()} />} value={money(c().amount)} />
              <div class="acts">
                <Action label={t("Not a contract")} glyph="IconClose" disabled={busy()} onClick={() => decide(c().name, false)} />
                <Action label={t("It's a contract")} glyph="IconCheck" main disabled={busy()} onClick={() => decide(c().name, true)} />
              </div>
            </Card>
          )}
        </Show>
        <Card title={t("Up next")} hueIndex={0}>
          <Show when={list().length} fallback={<EmptyState nested art="empty-protocol" title={t("No contracts yet.")} />}>
            <div class="rows">
              <For each={list()}>
                {(c) => <Row name={c.name} sub={when(c)} tile={<PlaceTile b={c} />} value={money(c.amount)} under={under(c)} picked={wide() ? c.id === current()?.id : undefined} onClick={() => (wide() ? pick(c.id) : open({ kind: "contract", id: c.name }))} />}
              </For>
            </div>
          </Show>
        </Card>
      </div>
      <Show when={wide() && current()?.id} keyed>{(_) => <aside class="pane glim-hue"><h2>{current()!.name}</h2><Body c={current()!} /><div class="acts"><Acts c={current()!} /></div></aside>}</Show>
    </div>
  );
}

export function ContractWindow(props: { name: string }) {
  const contract = held(() => state.contracts, untrack(() => props.name));
  closeWithout(contract);
  return <Show when={contract()}>{(c) => <SheetFrame title={c().name} foot={<Acts c={c()} shut />}><Body c={c()} /></SheetFrame>}</Show>;
}
/** What can be done with a contract, in the foot of its window or below it in the pane. */
function Acts(props: { c: Contract; shut?: boolean }) {
  const { busy, run } = useBusy();
  const drop = () => run(async () => {
    const gone = props.c.name;
    if (await tell({ do: "deleteContract", name: gone })) { close(); sayDone(t("{name} is no longer among your contracts.", { name: gone })); }
  });
  return (
    <>
      <Show when={!props.c.theirs}><Drop label={t("Not a contract")} ask={t("Really remove?")} disabled={busy()} onClick={drop} /></Show>
      <Show when={props.shut}><Shut /></Show>
      <Show when={!props.c.theirs && !state.loans.some((l) => l.name === props.c.name) && wayOut(props.c)}><Action label={t("Cancellation")} glyph="IconMail" class="at-cancel" onClick={() => open({ kind: "cancel", id: props.c.name })} /></Show>
    </>
  );
}
function Body(props: { c: Contract }) {
  const name = () => props.c.name;
  const loan = () => state.loans.find((l) => l.name === name());
  const bookings = () => state.bookings.filter((b) => b.contract === name());
  const found = () => foundRhythm(bookings().map((b) => b.day));
  const next = () => nextDebit(props.c);
  const change = (patch: Partial<Contract>) => patchContract(props.c.id!, () => patch);
  const head = () => (monthly(props.c) ? t("a month, {sum} a year", { sum: euros(props.c.amount * 12) }) : t("{rhythm}, which makes {sum} a month", { rhythm: rhythmOf(props.c)[2], sum: money(perMonth(props.c)) }));
  const facts = () => {
    const { from, start, term, until, notice, account } = props.c;
    const terms = props.c.theirs ? undefined : () => open({ kind: "notice", id: name() });
    const list: [string, string, (() => void)?][] = [];
    if (next()) list.push([t("Next debit"), dayOpen(props.c) ? farMonth(next()!.slice(0, 7)) : dayAhead(next()!)]);
    if (account) list.push([t("Account"), accountName(account)]);
    list.push([start && start > today() ? t("Starts") : t("Running since"), start ? farDay(start) : farMonth(from)]);
    const end = termEnd(props.c);
    if (term && end && !loan()) list.push([t("Minimum term"), t("{term}, until {day}", { term: spellMonths(term), day: farDay(end) }), terms]);
    if (until) list.push([over(props.c) ? t("Ended") : t("Ends"), farMonth(until)]);
    if (loan()) list.push([t("Notice period"), sayNotice(notice) || t("ends with the last payment")]);
    else list.push([term ? t("Notice period") : t("Term and cancellation"), noticeOf(props.c) || t("not known yet"), terms]);
    return list;
  };
  const why = () => {
    const f = found();
    if (!f) return t("After the second debit the app works out by itself how often it comes.");
    return f[0] === (props.c.every ?? 1) ? t("Worked out from your debits. If it isn't right, you can change it here.") : t("Changed by you. Going by the debits it is {rhythm}.", { rhythm: inside(f[1]) });
  };
  /** Whoever begins in the middle of the rhythm has less than the whole debit ready the first time. */
  const reserveWhy = () => {
    const { amount, saved } = props.c;
    const each = perMonth(props.c);
    if (!next()) return t("No more debits are coming, so nothing more is set aside.");
    const ready = (saved ?? each) + each * Math.max(0, between(thisMonth(), next()!.slice(0, 7)));
    const start = ready > amount - each / 2 ? t("That way the money is ready when the {sum} is debited.", { sum: money(amount) }) : t("That adds up to {ready} by the next debit, and to the full {sum} every time after that.", { ready: money(ready), sum: money(amount) });
    return `${start} ${t("In return you have {sum} less to spend every month.", { sum: money(each) })}`;
  };
  const remind = (on: boolean) => {
    if (on) void hearNews();
    void change({ remind: on, ...(on && { remindFrom: today() }) });
  };
  return (
    <div class="stack">
      <div class="head"><p class="big glim-num">{money(props.c.amount)}</p><p class="quiet">{head()}</p></div>
      <Show when={props.c.before}>{(before) => <p class="note">{t(props.c.amount > before().amount ? "Has cost {sum} more since {month}." : "Has cost {sum} less since {month}.", { month: monthName(since(props.c)), sum: money(Math.abs(props.c.amount - before().amount)) })}</p>}</Show>
      <Show when={monthly(props.c)}><Prices c={props.c} /></Show>
      <Facts list={facts()} />
      <Fitting c={props.c} />
      <ContractPotRow c={props.c} />
      <Show when={loan()}>{(l) => <div class="rows"><Row name={t("Go to the loan")} sub={t("What you still owe, interest and one-off payment")} tile={<Tile art={l().art} />} onClick={() => open({ kind: "loan", id: l().id })} /></div>}</Show>
      <Show when={!loan() && props.c.until}>{(until) => <p class="note ok" role="status">{t(over(props.c) ? "Cancelled. The contract ended in {month}." : "Cancelled. The contract ends in {month}.", { month: farMonth(until()) })}</p>}</Show>
      <Show when={!monthly(props.c) && bookings().length > 0}><h3 class="cap">{t("Debited so far")}</h3><Facts list={bookings().slice(0, 4).map((b) => [longDay(b.day).replace(/^\S+ /, ""), money(-(b.split?.sum ?? b.amount))])} /></Show>
      <Show when={props.c.theirs}><p class="from">{t("Only whoever created this contract can change it.")}</p></Show>
      <Show when={!loan() && !props.c.theirs}>
        <div class="labelled rhythm"><Cap hint={why()}>{t("How often|a contract is debited")}</Cap>
          <PeriodPick label={t("How often|a contract is debited")} list={RHYTHMS.map(([n, label]) => [`${n}m`, label])} units={["m"]} value={`${props.c.every ?? 1}m`} later onChange={(period) => change({ every: parseInt(period) })} />
        </div>
        <div class="rows">
          <Show when={!monthly(props.c)}>
            <Switch label={t("Set aside {sum} every month", { sum: money(perMonth(props.c)) })} hint={reserveWhy()} art="z-sparferkel" checked={!!props.c.reserve} onChange={(reserve) => change({ reserve })} />
          </Show>
          <Switch label={t("Remind me to cancel")} art="z-glocke" checked={props.c.remind} onChange={remind} />
        </div>
        <Show when={props.c.remind && !props.c.until}><Reminder c={props.c} onChange={change} /></Show>
        <Show when={wayOut(props.c)}>
          <PapersFields id={props.c.id!} />
        </Show>
      </Show>
    </div>
  );
}
/** Debits that may belong to a contract as well, which one press ties to it. */
function Fitting(props: { c: Contract }) {
  const { busy, run } = useBusy();
  const list = () => state.bookings.filter((b) => props.c.fitting?.includes(b.id));
  const tie = (b: Booking) => run(async () => {
    const { name } = props.c;
    if (await tell({ do: "tieDebit", name, booking: b.id })) sayDone(t("The transaction from {day} now belongs to {name}.", { day: shortDay(b.day), name }));
  });
  return (
    <Show when={list().length}>
      <div class="labelled"><Cap hint={t("{tap} the transaction to make it part of this contract. Whoever can see the transaction can then see the contract too.", { tap: tap() })}>{t("Does this belong here too?")}</Cap>
        <div class="rows">
          <For each={list()}>{(b) => <Row name={nameOfBooking(b)} sub={`${shortDay(b.day)}, ${accountName(b.account)}`} tile={<BookingTile b={b} />} value={money(-(b.split?.sum ?? b.amount))} onClick={() => { if (!busy()) void tie(b); }} />}</For>
        </div>
      </div>
    </Show>
  );
}
/** What a monthly contract took in the last months. */
function Prices(props: { c: Contract }) {
  const paid = (m: string) => (m < props.c.from || (props.c.until && m > props.c.until) ? 0 : priceIn(props.c, m));
  const top = () => Math.max(...months().map(paid)) || 1;
  return (
    <div class="months still low" role="img" aria-label={months().map((m) => `${monthName(m)} ${money(paid(m))}`).join(", ")}>
      <For each={months()}>{(m) => <span class={m === thisMonth() ? "mon now" : "mon"}><span class="col"><i style={{ height: `${(paid(m) / top()) * 100}%` }} /></span><span>{monthShort(m)}</span></span>}</For>
    </div>
  );
}
