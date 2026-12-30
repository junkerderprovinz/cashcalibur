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
import { language, locale, plural, t } from "./i18n.ts";
import { covers, debts, loanNow, putLoan, withExtra, type LoanNow } from "./loans.ts";
import { onlyChanges } from "./merge.ts";
import { nextDebit } from "./rhythm.ts";
import { state } from "./state.ts";
import { attempt, close, closeWithout, open, say, sayDone, tell, useSent } from "./store.ts";
import { Portrait, ThingRow } from "./things.tsx";
import { Action, Bar, CategoryTile, Curve, Drop, Facts, Hero, Limited, Row, SheetFrame, Shut, Tile, saveFoot, steps, type FrameParts } from "./ui.tsx";

const percent = (n: number) => t("{rate}%", { rate: n.toLocaleString(locale, { maximumFractionDigits: 2 }) });
export function LoanRow(props: { l: Loan }) {
  const n = createMemo(() => loanNow(props.l));
  const owed = () => n().left > 0;
  return <ThingRow art={props.l.art} name={props.l.name} sub={owed() ? t("until {month}", { month: farMonth(n().end) }) : t("paid off")} value={euros(n().left)} under={owed() ? t("{sum} a month", { sum: money(n().pay) }) : undefined} share={n().share} onClick={() => open({ kind: "loan", id: props.l.id })} />;
}
function Ahead(props: { left: number; ahead: { month: string; left: number }[]; at: number; onPick: (i: number) => void }) {
  const points = () => [{ v: props.left, label: t("today"), say: `${t("Today")}, ${euros(props.left)}` }, ...props.ahead.map((s) => ({ v: s.left, label: farMonth(s.month), say: `${farMonth(s.month)}, ${euros(s.left)}` }))];
  return <Curve now={0} at={props.at} onPick={props.onPick} label={t("Month")} points={points()} />;
}

export function Loans() {
  const d = createMemo(() => debts(state.loans));
  const [picked, setAt] = createSignal(0);
  const at = () => Math.min(picked(), d().ahead.length);
  const here = () => (at() ? d().ahead[at() - 1] : null);
  return (
    <Show when={state.loans.length} fallback={<div class="blank glim-hue"><Portrait art="kredit" /><h2>{t("Are you paying something off?")}</h2><p class="said">{t("Add your loan. Then you can see how much you still owe and when the last payment is due.")}</p><Action label={t("Add a loan")} glyph="IconAdd" main onClick={() => open({ kind: "loan" })} /></div>}>
      <div class="grid two">
        <div class="stack">
          <Hero label={here() ? t("Still owed in {month}", { month: farMonth(here()!.month) }) : t("Still to pay off")} value={here()?.left ?? d().left} format={money}>
            <span class="hero-line">{d().left > 0 ? t("{sum} a month, debt-free in {month}", { sum: money(d().pay), month: farMonth(d().end) }) : t("Everything is paid off")}</span>
          </Hero>
          <Show when={d().ahead.length}><Ahead left={d().left} ahead={d().ahead} at={at()} onPick={setAt} /></Show>
        </div>
        <div class="stack gap">
          <Card title={t("Your loans")} hint={t("You can add a one-off payment to any loan. After that the monthly payment goes down, or you are done sooner.")} hueIndex={6}>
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
    setRate(String(l.rate).replace(".", language === "de" ? "," : "."));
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
    say(t(start ? "{name} is saved." : "{name} is added, to your contracts as well.", { name: l.name }));
  });
  const drop = () => run(async () => {
    const gone = loan!().name;
    if (await tell({ do: "deleteLoan", id: start!.id })) { close(); sayDone(t("{name} is deleted. The transactions stay.", { name: gone })); }
  });
  const formBody = () => (
    <div class="stack">
      <SymbolButton art={shown()} onClick={() => setStep("art")} />
      <Field label={t("Name")} hint={t("Name, such as Car loan")} value={name()} onChange={setName} />
      <Show when={twice()}><p class="note warn" role="alert">{t("That name is already taken.")}</p></Show>
      <Field label={t("{sign} borrowed", { sign: currencySign() })} hint={t("Amount borrowed, in {sign}", { sign: currencySign() })} value={sum()} onChange={setSum} clean={amountOnly} number />
      <Field label={t("% interest a year")} hint={t("Interest a year, in %")} value={rate()} onChange={setRate} clean={amountOnly} number />
      <Field label={t("{sum} a month", { sum: currencySign() })} hint={t("Monthly payment, in {sign}", { sign: currencySign() })} value={pay()} onChange={setPay} clean={amountOnly} number />
      <div class="rows"><Row name={t("First payment")} sub={farMonth(from())} tile={<Tile art="z-kalender" />} onClick={() => setStep("month")} /></div>
      <Show when={typed().endless}><p class="note warn" role="alert">{t("This payment doesn't even cover the interest. The loan would never be paid off.")}</p></Show>
      <Show when={typed().long}><p class="note warn" role="alert">{t("With this payment you would be paying for more than 100 years.")}</p></Show>
      <Show when={typed().now}>{(n) => <p class="note ok" role="status">{n().left > 0 ? t("You still owe {sum} today, and the last payment is due in {month}.", { sum: euros(n().left), month: farMonth(n().end) }) : t("This loan is already paid off.")}</p>}</Show>
    </div>
  );
  // The debit can be found meanwhile, on another device for one.
  const at = createMemo(() => (step() === "debit" && !loan!().debits ? "view" : step()));
  const parts = steps(at, (now): FrameParts => {
    switch (now) {
      case "art": return { title: t("Choose a picture"), back: form, body: <ArtGrid value={shown()} onPick={(a) => { setArt(a); form(); }} hint={t("For example car or house")} /> };
      case "month": return { title: t("When was the first payment?"), back: form, foot: <Action label={t("Back")} glyph="IconBack" onClick={form} />, body: <MonthPick value={from()} last={`${Number(thisMonth().slice(0, 4)) + 1}-12`} onPick={(m) => { setFrom(m); form(); }} /> };
      case "form": return { title: start ? t("Edit loan") : t("Add a loan"), back: start && view, body: formBody(), foot: <><Show when={start}><Drop ask={t("Really delete?")} disabled={busy()} onClick={drop} /></Show>{saveFoot(start ? t("Save") : t("Add|an entry"), save, () => !typed().l.name || !typed().now || twice() || busy(), start ? "IconSave" : "IconCheck")}</> };
      case "extra": return extraStep(loan!, view);
      case "debit": return debitStep(loan!, view);
      case "view": return { get title() { return loan!().name; }, body: <LoanView l={loan!()} onDebit={() => setStep("debit")} />, foot: <><Shut /><Show when={!loan!().theirs}><Action label={t("Edit")} glyph="IconPencil" onClick={edit} /></Show><Show when={!loan!().theirs && loanNow(loan!()).left > 0}><Action class="at-extra" label={t("One-off payment")} glyph="IconCoins" main onClick={() => setStep("extra")} /></Show></> };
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
    const list: [string, string][] = [[t("Monthly payment"), money(pay)], [t("Next payment"), debit(next)], [t("Paid off"), farMonth(end)], [t("Still to come"), plural(months, "1 payment", "{n} payments")], [t("Interest rate"), props.l.rate ? percent(props.l.rate) : t("no interest")]];
    return props.l.rate ? [...list, [t("Interest until the end"), money(interest)] as [string, string]] : list;
  };
  const drop = (e: Extra) => run(async () => {
    if (await attempt(putLoan({ ...props.l, extras: props.l.extras.filter((x) => x !== e) }))) sayDone(t("The one-off payment is removed."));
  });
  return (
    <div class="stack">
      <div class="head"><p class="big glim-num">{money(here()?.left ?? n().left)}</p><p class="quiet">{here() ? t("still owed in {month}", { month: farMonth(here()!.month) }) : t("still owed of {sum}", { sum: euros(props.l.sum) })}</p></div>
      <Bar share={n().share} />
      <Show when={n().left > 0} fallback={<p class="note ok">{t("You did it! This loan is paid off.")}</p>}>
        <Ahead left={n().left} ahead={n().ahead} at={at()} onPick={setAt} />
        <Facts list={facts()} />
        <Show when={!props.l.theirs && props.l.debits}><div class="rows"><Row class="at-debit" name={t("Debit")} sub={t("None found yet")} tile={<Tile art="z-rechnung" />} onClick={() => props.onDebit()} /></div></Show>
      </Show>
      <Show when={props.l.extras.length}>
        <div class="rows">
          <For each={props.l.extras}>{(e) => <Row name={t("{sum} paid extra", { sum: money(e.amount) })} sub={`${shortDay(e.day)}, ${e.mode === "less" ? t("lower payment") : t("done sooner")}`} tile={<Tile art="z-muenzstapel" />} end={props.l.theirs ? undefined : <Action label={t("Remove")} ask={t("Really?")} glyph="IconTrash" disabled={busy()} onClick={() => drop(e)} />} />}</For>
        </div>
      </Show>
      <Show when={props.l.theirs}><p class="from">{t("Only whoever created its contract can change this loan.")}</p></Show>
    </div>
  );
}

/** The regular bookings of which one can be the rate. */
function debitStep(loan: Accessor<Loan>, back: () => void): FrameParts {
  const { busy, run } = useBusy();
  const tie = (d: Debit) => run(async () => {
    if (!(await attempt(putLoan(loan(), d)))) return;
    back();
    say(t("{debit} now belongs to {loan}.", { debit: d.name, loan: loan().name }));
  });
  return {
    title: t("Which transaction is the payment?"), back, foot: <Action label={t("Back")} glyph="IconBack" onClick={back} />,
    body: (
      <Show when={loan().debits?.length} fallback={<p class="nothing">{t("No regular transaction fits right now. The payment has to have been debited three times first.")}</p>}>
        <div class="stack">
          <p class="said">{t("{tap} the transaction that pays off {loan}. That way the payment only counts once.", { tap: tap(), loan: loan().name })}</p>
          <Limited items={loan().debits!} all={t("Show all")} render={(d) => <Row name={d.name} sub={t("Every month, last on {day}", { day: shortDay(d.day) })} tile={<CategoryTile name={d.category ?? null} sub={d.sub} />} value={money(d.amount)} onClick={() => { if (!busy()) void tie(d); }} />} />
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
  const saves = (x: LoanNow) => (amount() > 0 && n().interest - x.interest >= 1 ? <span class="sb">{t("{sum} interest saved", { sum: euros(n().interest - x.interest) })}</span> : undefined);
  const ways: Option[] = [
    { id: "less", name: t("Less each month"), get sub() { return amount() > 0 ? t("{new} instead of {old}", { new: money(less().pay), old: money(n().pay) }) : t("Still done in {month}", { month: farMonth(n().end) }); }, get end() { return saves(less()); } },
    { id: "sooner", name: t("Done sooner"), get sub() { return amount() > 0 ? t("{new} instead of {old}", { new: farMonth(sooner().end), old: farMonth(n().end) }) : t("The payment stays {sum}", { sum: money(n().pay) }); }, get end() { return saves(sooner()); } },
  ];
  let sent: { typed: string; loan: Loan } | undefined;
  const put = () => run(async () => {
    const typed = `${amount()} ${mode()}`;
    // The payment can be in the loan already while its answer got lost, so another press sends the same loan again.
    if (sent?.typed !== typed) sent = { typed, loan: withExtra(loan(), { day: today(), amount: Math.min(amount(), n().left), mode: mode() }) };
    const then = loanNow(sent.loan);
    if (!(await attempt(putLoan(sent.loan)))) return;
    back();
    say(!then.left ? t("That pays off {loan}.", { loan: sent.loan.name }) : mode() === "less" ? t("Your new monthly payment is {sum}.", { sum: money(then.pay) }) : t("You will be done in {month}.", { month: farMonth(then.end) }));
  });
  return {
    title: t("One-off payment"), back,
    foot: <><Action label={t("Back")} glyph="IconBack" onClick={back} /><Action label={t("Add|an entry")} glyph="IconCheck" main disabled={!(amount() > 0) || busy()} onClick={put} /></>,
    body: (
      <div class="stack">
        <AmountInput label={t("One-off payment")} focus value={text()} onChange={setText} />
        <p class="quiet center">{t("You still owe {sum}", { sum: money(n().left) })}</p>
        <Show when={amount() > 0 && all()} fallback={(
          <Options label={t("What this changes")} value={mode()} onChange={(v) => setMode(v as Extra["mode"])} items={ways} />
        )}>
          <p class="note ok" role="status">{t("That pays off the whole loan. You don't need more than {sum}.", { sum: money(n().left) })}</p>
        </Show>
        <p class="from">{t("You have to transfer the money yourself. Ask your bank first whether the extra payment costs anything.")}</p>
      </div>
    ),
  };
}
