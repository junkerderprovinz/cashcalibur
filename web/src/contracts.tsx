import { For, Show, untrack } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { useBusy } from "./busy.ts";
import { months, thisMonth, today } from "./calendar.ts";
import { PapersFields, Reminder, wayOut } from "./cancel.tsx";
import { between, perMonth, priceIn, type Booking, type Contract } from "./data.ts";
import { daysBetween, euros, farDay, farMonth, longDay, money, monthName, monthShort, shortDay } from "./format.ts";
import { tap } from "./hints.ts";
import { noticeOf, spellMonths, termEnd } from "./notice.ts";
import { usePane } from "./pane.ts";
import { PeriodPick } from "./period-pick.tsx";
import { ContractPotRow } from "./pot.tsx";
import { hearNews } from "./push.ts";
import { RHYTHMS, dayOpen, foundRhythm, monthAfter, nextDebit, over, rhythmOf } from "./rhythm.ts";
import { state } from "./state.ts";
import { close, closeWithout, held, lastDebit, nameOfBooking, open, patchContract, placeOf, sayDone, tell } from "./store.ts";
import { Action, BookingTile, CategoryTile, Drop, Facts, Hero, Row, SheetFrame, Shut, Switch, Tile, accountName, useWidth } from "./ui.tsx";

const monthly = (c: Contract) => (c.every ?? 1) === 1;
/** The month a contract without a next debit ends in, or took its last one where nobody has cancelled it. */
const lastMonth = (c: Contract) => c.until ?? lastDebit(c.name)!.day.slice(0, 7);
/** "Alle 2 Monate" as it stands within a sentence. */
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
    if (!next) return c.until ? `${over(c) ? "beendet" : "endet"} im ${farMonth(c.until)}` : `zuletzt im ${farMonth(lastMonth(c))} abgebucht`;
    if (dayOpen(c)) return farMonth(next.slice(0, 7));
    return monthly(c) ? shortDay(next) : `${dayAhead(next)}, ${inside(rhythmOf(c)[1])}`;
  };
  const under = (c: Contract) => (dearer(c) ? "teurer geworden" : monthly(c) ? undefined : `${euros(perMonth(c))} im Monat`);
  const decide = (name: string, take: boolean) => run(async () => {
    if (await tell({ do: take ? "takeCandidate" : "declineCandidate", name })) sayDone(take ? `${name} steht jetzt bei deinen Verträgen.` : "Gut, das bleibt eine normale Buchung.");
  });
  return (
    <div class={wide() ? "panes" : undefined}>
      <div class="stack">
        <Hero label="Verträge im Monat" value={sum()} format={money}><span class="hero-line">{euros(sum() * 12)} im Jahr</span></Hero>
        <Show when={state.candidates.at(0)}>
          {(c) => (
            <Card title="Neu erkannt" hueIndex={2}>
              <Row name={c().name} sub={`seit ${monthName(c().from)} ${inside(rhythmOf(c())[1])}`} tile={<PlaceTile b={c()} />} value={money(c().amount)} />
              <div class="acts">
                <Action label="Kein Vertrag" glyph="IconClose" disabled={busy()} onClick={() => decide(c().name, false)} />
                <Action label="Ist ein Vertrag" glyph="IconCheck" main disabled={busy()} onClick={() => decide(c().name, true)} />
              </div>
            </Card>
          )}
        </Show>
        <Card title="Als Nächstes" hueIndex={0}>
          <Show when={list().length} fallback={<EmptyState nested art="empty-protocol" title="Noch kein Vertrag." />}>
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
    if (await tell({ do: "deleteContract", name: gone })) { close(); sayDone(`${gone} steht nicht mehr bei den Verträgen.`); }
  });
  return (
    <>
      <Show when={!props.c.theirs}><Drop label="Kein Vertrag" ask="Wirklich entfernen?" disabled={busy()} onClick={drop} /></Show>
      <Show when={props.shut}><Shut /></Show>
      <Show when={!props.c.theirs && !state.loans.some((l) => l.name === props.c.name) && wayOut(props.c)}><Action label="Kündigung" glyph="IconMail" class="at-cancel" onClick={() => open({ kind: "cancel", id: props.c.name })} /></Show>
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
  const head = () => (monthly(props.c) ? `im Monat, ${euros(props.c.amount * 12)} im Jahr` : `${rhythmOf(props.c)[2]}, auf den Monat gerechnet ${money(perMonth(props.c))}`);
  const facts = () => {
    const { from, start, term, until, notice, account } = props.c;
    const terms = props.c.theirs ? undefined : () => open({ kind: "notice", id: name() });
    const list: [string, string, (() => void)?][] = [];
    if (next()) list.push(["Nächste Abbuchung", dayOpen(props.c) ? farMonth(next()!.slice(0, 7)) : dayAhead(next()!)]);
    if (account) list.push(["Konto", accountName(account)]);
    list.push([start && start > today() ? "Beginnt" : "Läuft seit", start ? farDay(start) : farMonth(from)]);
    const end = termEnd(props.c);
    if (term && end && !loan()) list.push(["Mindestlaufzeit", `${spellMonths(term)}, bis ${farDay(end)}`, terms]);
    if (until) list.push([over(props.c) ? "Beendet" : "Endet", farMonth(until)]);
    if (loan()) list.push(["Kündigungsfrist", notice || "endet mit der letzten Rate"]);
    else list.push([term ? "Kündigungsfrist" : "Laufzeit und Kündigung", noticeOf(props.c) || "noch nicht bekannt", terms]);
    return list;
  };
  const why = () => {
    const f = found();
    if (!f) return "Nach der zweiten Abbuchung erkennt die App den Rhythmus von selbst.";
    return f[0] === (props.c.every ?? 1) ? "An deinen Abbuchungen erkannt. Stimmt es nicht, änderst du es hier." : `Von dir geändert. An den Abbuchungen erkannt: ${inside(f[1])}.`;
  };
  /** Whoever begins in the middle of the rhythm has less than the whole debit ready the first time. */
  const reserveWhy = () => {
    const { amount, saved } = props.c;
    const each = perMonth(props.c);
    if (!next()) return "Es kommt keine Abbuchung mehr, deshalb wird nichts mehr zurückgelegt.";
    const ready = (saved ?? each) + each * Math.max(0, between(thisMonth(), next()!.slice(0, 7)));
    const start = ready > amount - each / 2 ? `So liegt das Geld bereit, wenn die ${money(amount)} abgebucht werden.` : `Bis zur nächsten Abbuchung kommen so ${money(ready)} zusammen, ab dann immer die ganzen ${money(amount)}.`;
    return `${start} Dafür kannst du jeden Monat ${money(each)} weniger ausgeben.`;
  };
  const remind = (on: boolean) => {
    if (on) void hearNews();
    void change({ remind: on, ...(on && { remindFrom: today() }) });
  };
  return (
    <div class="stack">
      <div class="head"><p class="big glim-num">{money(props.c.amount)}</p><p class="quiet">{head()}</p></div>
      <Show when={props.c.before}>{(before) => <p class="note">Kostet seit {monthName(since(props.c))} {money(Math.abs(props.c.amount - before().amount))} {props.c.amount > before().amount ? "mehr" : "weniger"}.</p>}</Show>
      <Show when={monthly(props.c)}><Prices c={props.c} /></Show>
      <Facts list={facts()} />
      <Fitting c={props.c} />
      <ContractPotRow c={props.c} />
      <Show when={loan()}>{(l) => <div class="rows"><Row name="Zum Kredit" sub="Restschuld, Zinsen und Einmalzahlung" tile={<Tile art={l().art} />} onClick={() => open({ kind: "loan", id: l().id })} /></div>}</Show>
      <Show when={!loan() && props.c.until}>{(until) => <p class="note ok" role="status">{over(props.c) ? `Gekündigt. Der Vertrag endete im ${farMonth(until())}.` : `Gekündigt. Der Vertrag endet im ${farMonth(until())}.`}</p>}</Show>
      <Show when={!monthly(props.c) && bookings().length > 0}><h3 class="cap">Bisher abgebucht</h3><Facts list={bookings().slice(0, 4).map((b) => [longDay(b.day).replace(/^\S+ /, ""), money(-(b.split?.sum ?? b.amount))])} /></Show>
      <Show when={props.c.theirs}><p class="from">Ändern kann diesen Vertrag nur, wer ihn angelegt hat.</p></Show>
      <Show when={!loan() && !props.c.theirs}>
        <div class="labelled rhythm"><span class="cap">Rhythmus</span>
          <PeriodPick label="Rhythmus" list={RHYTHMS.map(([n, label]) => [`${n}m`, label])} units={["m"]} value={`${props.c.every ?? 1}m`} later onChange={(period) => change({ every: parseInt(period) })} />
          <p class="from">{why()}</p>
        </div>
        <div class="rows">
          <Show when={!monthly(props.c)}>
            <Switch label={`Jeden Monat ${money(perMonth(props.c))} einplanen`} art="z-sparferkel" checked={!!props.c.reserve} onChange={(reserve) => change({ reserve })} />
            <p class="from reserve-why">{reserveWhy()}</p>
          </Show>
          <Switch label="Ans Kündigen erinnern" art="z-glocke" checked={props.c.remind} onChange={remind} />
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
    if (await tell({ do: "tieDebit", name, booking: b.id })) sayDone(`Die Buchung vom ${shortDay(b.day)} zählt jetzt zu ${name}.`);
  });
  return (
    <Show when={list().length}>
      <div class="labelled"><h3 class="cap">Gehört das auch dazu?</h3>
        <div class="rows">
          <For each={list()}>{(b) => <Row name={nameOfBooking(b)} sub={`${shortDay(b.day)}, ${accountName(b.account)}`} tile={<BookingTile b={b} />} value={money(-(b.split?.sum ?? b.amount))} onClick={() => { if (!busy()) void tie(b); }} />}</For>
        </div>
        <p class="from">{tap()} die Buchung an, dann zählt sie zu diesem Vertrag. Wer die Buchung sieht, sieht dann auch den Vertrag.</p>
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
