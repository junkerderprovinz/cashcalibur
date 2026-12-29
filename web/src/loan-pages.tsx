import { For, Show, createMemo, createSignal, untrack, type Accessor } from "solid-js";
import { Card } from "@glimstone/solid";
import { useBusy } from "./busy.ts";
import { thisMonth, today } from "./calendar.ts";
import { ArtGrid, guess } from "./categories.tsx";
import { OPTIONAL } from "./catalog.ts";
import { fromEntry, type Debit, type Extra, type Loan } from "./data.ts";
import { AmountInput, Field, MonthPick, Options, SymbolButton, amountOnly, type Option } from "./fields.tsx";
import { currencySign, euros, farMonth, money, plainAmount, shortDay, toNumber, toRate } from "./format.ts";
import { tap } from "./hints.ts";
import { covers, debts, loanNow, putLoan, withExtra, type LoanNow } from "./loans.ts";
import { onlyChanges } from "./merge.ts";
import { nextDebit } from "./rhythm.ts";
import { state } from "./state.ts";
import { attempt, close, closeWithout, open, say, sayDone, tell, useSent } from "./store.ts";
import { Portrait, ThingRow } from "./things.tsx";
import { Action, Bar, CategoryTile, Curve, Drop, Facts, Hero, Limited, Row, SheetFrame, Shut, Tile, saveFoot, steps, type FrameParts } from "./ui.tsx";

const percent = (n: number) => `${n.toLocaleString("de-DE", { maximumFractionDigits: 2 })} %`;
export function LoanRow(props: { l: Loan }) {
  const n = createMemo(() => loanNow(props.l));
  const owed = () => n().left > 0;
  return <ThingRow art={props.l.art} name={props.l.name} sub={owed() ? `bis ${farMonth(n().end)}` : "abbezahlt"} value={euros(n().left)} under={owed() ? `${money(n().pay)} im Monat` : undefined} share={n().share} onClick={() => open({ kind: "loan", id: props.l.id })} />;
}
function Ahead(props: { left: number; ahead: { month: string; left: number }[]; at: number; onPick: (i: number) => void }) {
  const points = () => [{ v: props.left, label: "heute", say: `Heute, ${euros(props.left)}` }, ...props.ahead.map((s) => ({ v: s.left, label: farMonth(s.month), say: `${farMonth(s.month)}, ${euros(s.left)}` }))];
  return <Curve now={0} at={props.at} onPick={props.onPick} label="Monat" points={points()} />;
}

export function Loans() {
  const d = createMemo(() => debts(state.loans));
  const [picked, setAt] = createSignal(0);
  const at = () => Math.min(picked(), d().ahead.length);
  const here = () => (at() ? d().ahead[at() - 1] : null);
  return (
    <Show when={state.loans.length} fallback={<div class="blank glim-hue"><Portrait art="kredit" /><h2>Zahlst du etwas ab?</h2><p class="said">Trag deinen Kredit ein. Dann siehst du, wie viel noch offen ist und wann die letzte Rate kommt.</p><Action label="Kredit eintragen" glyph="IconAdd" main onClick={() => open({ kind: "loan" })} /></div>}>
      <div class="grid two">
        <div class="stack">
          <Hero label={here() ? `Noch offen im ${farMonth(here()!.month)}` : "Noch abzuzahlen"} value={here()?.left ?? d().left} format={money}>
            <span class="hero-line">{d().left > 0 ? `${money(d().pay)} im Monat, schuldenfrei im ${farMonth(d().end)}` : "Alles ist abbezahlt"}</span>
          </Hero>
          <Show when={d().ahead.length}><Ahead left={d().left} ahead={d().ahead} at={at()} onPick={setAt} /></Show>
        </div>
        <div class="stack gap">
          <Card title="Deine Kredite" hint="Zu jedem Kredit kannst du eine Einmalzahlung eintragen. Danach sinkt die Rate oder du bist früher fertig." hueIndex={6}>
            <div class="rows"><For each={state.loans}>{(l) => <LoanRow l={l} />}</For></div>
          </Card>
        </div>
      </div>
    </Show>
  );
}

export function LoanWindow(props: { id?: string }) {
  const id = untrack(() => props.id);
  if (!id) return <LoanSteps />;
  const loan = () => state.loans.find((l) => l.id === id);
  closeWithout(loan);
  return <Show when={loan()}>{(l) => <LoanSteps old={l} />}</Show>;
}
/** The rate of a loan counts as spending, so it needs a category that not everybody has. */
async function withCategory() {
  const entry = OPTIONAL.find((o) => o.art === "kredit")!;
  return state.categories.some((c) => c.name === entry.name || c.art === entry.art) || tell({ do: "addCategories", categories: [fromEntry(entry)] });
}

function LoanSteps(props: { old?: Accessor<Loan> }) {
  const loan = untrack(() => props.old);
  const start = untrack(() => loan?.());
  const { busy, run } = useBusy();
  const [step, setStep] = createSignal<"view" | "form" | "art" | "month" | "extra" | "debit">(start ? "view" : "form");
  const { sent, send } = useSent();
  const own = () => start?.id ?? state.loans.find((x) => x.name === sent())?.id;
  const [name, setName] = createSignal("");
  const [art, setArt] = createSignal<string>();
  const [sum, setSum] = createSignal("");
  const [rate, setRate] = createSignal("");
  const [pay, setPay] = createSignal("");
  const [from, setFrom] = createSignal(thisMonth());
  const shown = () => art() ?? guess(name()) ?? "kredit";
  const view = () => setStep("view");
  const form = () => setStep("form");

  const fields = () => ({ name: name().trim(), art: shown(), sum: toNumber(sum()), rate: toRate(rate()), pay: toNumber(pay()), from: from() });
  const [opened, setOpened] = createSignal<ReturnType<typeof fields>>();
  const edit = () => {
    const l = loan!();
    setName(l.name);
    setArt(l.art);
    setSum(plainAmount(l.sum));
    setRate(String(l.rate).replace(".", ","));
    setPay(plainAmount(l.pay));
    setFrom(l.from);
    setOpened(fields());
    form();
  };
  const typed = createMemo(() => {
    const [old, before] = [loan?.(), opened()];
    const l = { id: own(), ...(old && before ? onlyChanges(before, fields(), old) : fields()), extras: old?.extras ?? [] };
    const filled = l.sum > 0 && l.pay > 0 && l.rate >= 0;
    const endless = filled && !covers(l.sum, l.rate, l.pay);
    const now = filled && !endless ? loanNow(l as Loan) : null;
    const long = !!now?.left && !now.end;
    return { l, endless, long, now: long ? null : now };
  });
  const twice = () => !busy() && state.loans.some((x) => x.id !== own() && x.name.toLowerCase() === typed().l.name.toLowerCase());
  const save = () => run(async () => {
    const { l } = typed();
    if (!(await withCategory()) || !(await send(l.name, putLoan(l)))) return;
    if (start) view(); else close();
    say(start ? `${l.name} ist gespeichert.` : `${l.name} ist eingetragen, auch bei den Verträgen.`);
  });
  const drop = () => run(async () => {
    const gone = loan!().name;
    if (await tell({ do: "deleteLoan", id: start!.id })) { close(); sayDone(`${gone} ist gelöscht. Die Buchungen bleiben.`); }
  });
  const formBody = () => (
    <div class="stack">
      <SymbolButton art={shown()} onClick={() => setStep("art")} />
      <Field label="Name" hint="Name, etwa Autokredit" value={name()} onChange={setName} />
      <Show when={twice()}><p class="note warn" role="alert">Den Namen gibt es schon.</p></Show>
      <Field label={`${currencySign()} geliehen`} hint={`Geliehener Betrag, in ${currencySign()}`} value={sum()} onChange={setSum} clean={amountOnly} number />
      <Field label="% Zinsen im Jahr" hint="Zinsen im Jahr, in %" value={rate()} onChange={setRate} clean={amountOnly} number />
      <Field label={`${currencySign()} im Monat`} hint={`Rate im Monat, in ${currencySign()}`} value={pay()} onChange={setPay} clean={amountOnly} number />
      <div class="rows"><Row name="Erste Rate" sub={farMonth(from())} tile={<Tile art="z-kalender" />} onClick={() => setStep("month")} /></div>
      <Show when={typed().endless}><p class="note warn" role="alert">Diese Rate deckt nicht einmal die Zinsen. So wird der Kredit nie abbezahlt.</p></Show>
      <Show when={typed().long}><p class="note warn" role="alert">Mit dieser Rate zahlst du länger als 100 Jahre.</p></Show>
      <Show when={typed().now}>{(n) => <p class="note ok" role="status">{n().left > 0 ? `Heute sind noch ${euros(n().left)} offen, die letzte Rate kommt im ${farMonth(n().end)}.` : "Dieser Kredit ist schon abbezahlt."}</p>}</Show>
    </div>
  );
  // The debit can be found meanwhile, on another device for one.
  const at = createMemo(() => (step() === "debit" && !loan!().debits ? "view" : step()));
  const parts = steps(at, (now): FrameParts => {
    switch (now) {
      case "art": return { title: "Bild wählen", back: form, body: <ArtGrid value={shown()} onPick={(a) => { setArt(a); form(); }} hint="Zum Beispiel Auto oder Haus" /> };
      case "month": return { title: "Wann war die erste Rate?", back: form, foot: <Action label="Zurück" glyph="IconBack" onClick={form} />, body: <MonthPick value={from()} last={`${Number(thisMonth().slice(0, 4)) + 1}-12`} onPick={(m) => { setFrom(m); form(); }} /> };
      case "form": return { title: start ? "Kredit bearbeiten" : "Kredit eintragen", back: start && view, body: formBody(), foot: <><Show when={start}><Drop ask="Wirklich löschen?" disabled={busy()} onClick={drop} /></Show>{saveFoot(start ? "Speichern" : "Eintragen", save, () => !typed().l.name || !typed().now || twice() || busy(), start ? "IconSave" : "IconCheck")}</> };
      case "extra": return extraStep(loan!, view);
      case "debit": return debitStep(loan!, view);
      case "view": return { get title() { return loan!().name; }, body: <LoanView l={loan!()} onDebit={() => setStep("debit")} />, foot: <><Shut /><Show when={!loan!().theirs}><Action label="Bearbeiten" glyph="IconPencil" onClick={edit} /></Show><Show when={!loan!().theirs && loanNow(loan!()).left > 0}><Action class="at-extra" label="Einmalzahlung" glyph="IconCoins" main onClick={() => setStep("extra")} /></Show></> };
    }
  });
  return <SheetFrame steady title={parts().title!} at={at()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}

function LoanView(props: { l: Loan; onDebit: () => void }) {
  const { busy, run } = useBusy();
  const [at, setAt] = createSignal(0);
  const n = createMemo(() => loanNow(props.l));
  const here = () => (at() ? n().ahead[Math.min(at(), n().ahead.length) - 1] : undefined);
  /** Until the first debit nobody knows its day. */
  const debit = (month: string) => {
    const contract = state.contracts.find((c) => c.name === props.l.name && c.account);
    const day = contract && nextDebit(contract);
    return day ? shortDay(day) : farMonth(month);
  };
  const facts = () => {
    const { pay, next, end, months, interest } = n();
    const list: [string, string][] = [["Rate im Monat", money(pay)], ["Nächste Rate", debit(next)], ["Abbezahlt", farMonth(end)], ["Noch", months === 1 ? "1 Rate" : `${months} Raten`], ["Zinssatz", props.l.rate ? percent(props.l.rate) : "ohne Zinsen"]];
    return props.l.rate ? [...list, ["Zinsen bis zum Ende", money(interest)] as [string, string]] : list;
  };
  const drop = (e: Extra) => run(async () => {
    if (await attempt(putLoan({ ...props.l, extras: props.l.extras.filter((x) => x !== e) }))) sayDone("Die Einmalzahlung ist entfernt.");
  });
  return (
    <div class="stack">
      <div class="head"><p class="big glim-num">{money(here()?.left ?? n().left)}</p><p class="quiet">{here() ? `noch offen im ${farMonth(here()!.month)}` : `noch offen von ${euros(props.l.sum)}`}</p></div>
      <Bar share={n().share} />
      <Show when={n().left > 0} fallback={<p class="note ok">Geschafft! Dieser Kredit ist abbezahlt.</p>}>
        <Ahead left={n().left} ahead={n().ahead} at={at()} onPick={setAt} />
        <Facts list={facts()} />
        <Show when={!props.l.theirs && props.l.debits}><div class="rows"><Row class="at-debit" name="Abbuchung" sub="Noch keine gefunden" tile={<Tile art="z-rechnung" />} onClick={() => props.onDebit()} /></div></Show>
      </Show>
      <Show when={props.l.extras.length}>
        <div class="rows">
          <For each={props.l.extras}>{(e) => <Row name={`${money(e.amount)} extra gezahlt`} sub={`${shortDay(e.day)}, ${e.mode === "less" ? "Rate gesenkt" : "früher fertig"}`} tile={<Tile art="z-muenzstapel" />} end={props.l.theirs ? undefined : <Action label="Entfernen" ask="Wirklich?" glyph="IconTrash" disabled={busy()} onClick={() => drop(e)} />} />}</For>
        </div>
      </Show>
      <Show when={props.l.theirs}><p class="from">Ändern kann diesen Kredit nur, wer den Vertrag dazu angelegt hat.</p></Show>
    </div>
  );
}

/** The regular bookings of which one can be the rate. */
function debitStep(loan: Accessor<Loan>, back: () => void): FrameParts {
  const { busy, run } = useBusy();
  const tie = (d: Debit) => run(async () => {
    if (!(await attempt(putLoan(loan(), d)))) return;
    back();
    say(`${d.name} gehört jetzt zu ${loan().name}.`);
  });
  return {
    title: "Welche Buchung ist die Rate?", back, foot: <Action label="Zurück" glyph="IconBack" onClick={back} />,
    body: (
      <Show when={loan().debits?.length} fallback={<p class="nothing">Gerade passt keine regelmäßige Buchung. Dafür muss die Rate schon dreimal abgebucht worden sein.</p>}>
        <div class="stack">
          <p class="said">{tap()} die Buchung an, mit der du {loan().name} abzahlst. So zählt die Rate nur einmal.</p>
          <Limited items={loan().debits!} all="Alle anzeigen" render={(d) => <Row name={d.name} sub={`Jeden Monat, zuletzt am ${shortDay(d.day)}`} tile={<CategoryTile name={d.category ?? null} sub={d.sub} />} value={money(d.amount)} onClick={() => { if (!busy()) void tie(d); }} />} />
        </div>
      </Show>
    ),
  };
}

/** One extra payment and what it changes, either way. */
function extraStep(loan: Accessor<Loan>, back: () => void): FrameParts {
  const { busy, run } = useBusy();
  const [text, setText] = createSignal("");
  const [mode, setMode] = createSignal<Extra["mode"]>("less");
  const n = createMemo(() => loanNow(loan()));
  const amount = () => toNumber(text());
  const all = () => amount() >= n().left;
  const by = (mode: Extra["mode"]) => createMemo(() => loanNow(withExtra(loan(), { day: today(), amount: amount(), mode })));
  const [less, sooner] = [by("less"), by("sooner")];
  const saves = (x: LoanNow) => (amount() > 0 && n().interest - x.interest >= 1 ? <span class="sb">{euros(n().interest - x.interest)} Zinsen gespart</span> : undefined);
  const ways: Option[] = [
    { id: "less", name: "Weniger im Monat", get sub() { return amount() > 0 ? `${money(less().pay)} statt ${money(n().pay)}` : `Fertig bleibt ${farMonth(n().end)}`; }, get end() { return saves(less()); } },
    { id: "sooner", name: "Früher fertig", get sub() { return amount() > 0 ? `${farMonth(sooner().end)} statt ${farMonth(n().end)}` : `Die Rate bleibt ${money(n().pay)}`; }, get end() { return saves(sooner()); } },
  ];
  let sent: { typed: string; loan: Loan } | undefined;
  const put = () => run(async () => {
    const typed = `${amount()} ${mode()}`;
    // The payment can be in the loan already while its answer got lost, so another press sends the same loan again.
    if (sent?.typed !== typed) sent = { typed, loan: withExtra(loan(), { day: today(), amount: Math.min(amount(), n().left), mode: mode() }) };
    const then = loanNow(sent.loan);
    if (!(await attempt(putLoan(sent.loan)))) return;
    back();
    say(!then.left ? `${sent.loan.name} ist damit abbezahlt.` : mode() === "less" ? `Deine neue Rate ist ${money(then.pay)}.` : `Du bist im ${farMonth(then.end)} fertig.`);
  });
  return {
    title: "Einmalzahlung", back,
    foot: <><Action label="Zurück" glyph="IconBack" onClick={back} /><Action label="Eintragen" glyph="IconCheck" main disabled={!(amount() > 0) || busy()} onClick={put} /></>,
    body: (
      <div class="stack">
        <AmountInput label="Einmalzahlung" focus value={text()} onChange={setText} />
        <p class="quiet center">Offen sind noch {money(n().left)}</p>
        <Show when={amount() > 0 && all()} fallback={(
          <Options label="Was sich dadurch ändert" value={mode()} onChange={(v) => setMode(v as Extra["mode"])} items={ways} />
        )}>
          <p class="note ok" role="status">Damit ist der Kredit ganz abbezahlt. Mehr als {money(n().left)} brauchst du nicht.</p>
        </Show>
        <p class="from">Überweisen musst du das Geld selbst. Frag vorher deine Bank, ob die Sonderzahlung etwas kostet.</p>
      </div>
    ),
  };
}
