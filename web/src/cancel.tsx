import { Show, createSignal, untrack } from "solid-js";
import { Select } from "@glimstone/solid/Select";
import { useAutosave, type Autosave } from "./autosave.ts";
import { useBusy } from "./busy.ts";
import { thisMonth, today } from "./calendar.ts";
import type { Contract, Me, Papers } from "./data.ts";
import { Field, MonthPick } from "./fields.tsx";
import { saveFile, toClipboard } from "./files.ts";
import { daysBetween, farDay, farMonth } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { t, type Message } from "./i18n.ts";
import { deadlines, lastMonth, readNotice, reminderOf, spellNotice, spellPeriod, wayOut, type Way } from "./notice.ts";
import { longAgo } from "./periods.ts";
import { PeriodPick } from "./period-pick.tsx";
import { dayIn } from "./rhythm.ts";
import { state } from "./state.ts";
import { close, closeWithout, held, open, patchContract, prefer, say } from "./store.ts";
import { Action, SheetFrame, Switch, steps, useWidth } from "./ui.tsx";
import { DateWheels, YearDayWheels } from "./wheels.tsx";

export { deadlines, wayOut, type Way };

const lines = (...parts: (string | undefined)[]) => parts.map((s) => s?.trim()).filter(Boolean).join("\n");
/** The letter, without the parts nobody filled in. */
function write(c: Contract, me: Me, customer: string, w: Way) {
  const p = c.papers ?? {};
  const numbers = [customer.trim() && t("Customer number {number}", { number: customer.trim() }), p.number?.trim() && t("Contract number {number}", { number: p.number.trim() })].filter(Boolean).join(", ");
  const wish = w.end && w.end > today() ? t("I am writing to cancel my contract with effect from {day}, or failing that from the earliest possible date.", { day: farDay(w.end) }) : t("I am writing to cancel my contract with effect from the earliest possible date.");
  const name = me.name.trim() || t("Your name");
  return [
    lines(name, me.street, me.town), lines(p.company, p.street, p.town), farDay(today()), lines(t("Cancellation of {contract}", { contract: c.name }), numbers), t("Dear Sir or Madam,"),
    wish, t("Please confirm in writing that you have received this cancellation and when the contract ends."), `${t("Yours faithfully,")}\n${name}`,
  ].filter(Boolean).join("\n\n");
}
function SavedField(props: { label: string; hint?: string; field: Autosave }) {
  return <Field label={props.label} hint={props.hint} value={props.field.text()} onChange={props.field.type} onBlur={props.field.flush} />;
}
const paperField = (contract: string, key: keyof Papers) => useAutosave(
  () => state.contracts.find((c) => c.id === contract)?.papers?.[key] ?? "",
  (text) => patchContract(contract, (c) => ({ papers: { ...c.papers, [key]: text } })),
);

/** What the letter to the other side needs, kept with the contract while it is typed. */
export function PapersFields(props: { id: string }) {
  const field = (label: string, key: keyof Papers) => {
    const saved = paperField(untrack(() => props.id), key);
    return <SavedField label={label} field={saved} />;
  };
  return (
    <div class="labelled papers">
      <h3 class="cap">{t("Contract details")}</h3>
      {field(t("Customer number"), "customer")}{field(t("Contract number"), "number")}{field(t("Provider"), "company")}{field(t("Street and number"), "street")}{field(t("Postcode and town"), "town")}
    </div>
  );
}

const BEFORE: Record<string, string> = { 7: t("1 week before"), 14: t("2 weeks before"), "1m": t("1 month before"), "2m": t("2 months before") };
const AFTER: Record<string, string> = { "1m": t("In 1 month"), "3m": t("In 3 months"), "6m": t("In 6 months"), "12m": t("In 12 months") };
export function Reminder(props: { c: Contract; onChange: (patch: Partial<Contract>) => void }) {
  const r = () => reminderOf(props.c);
  const sign = () => (r().by ? "-" : "+");
  const when = () => (r().sent ? t("The reminder was due on {day}.", { day: farDay(r().day) }) : r().day <= today() ? t("The notification will reach your phone in a moment.") : t("You will get a notification on your phone on {day}.", { day: farDay(r().day) }));
  const last = () => (r().by ? t("You can cancel until {day}.", { day: farDay(r().by!) }) : wayOut(props.c)?.often ? t("You can cancel at any time.") : "");
  return (
    <div class="labelled remind">
      <Show when={sign()} keyed>
        <PeriodPick
          label={r().by ? t("How long before that the reminder comes") : t("How soon the reminder comes")} glyph="IconNotifications" units={["w", "d", "m"]} later
          list={r().choices.map((id): [string, string] => [id, (r().by ? BEFORE : AFTER)[id]])} value={r().at.replace(sign(), "")}
          onChange={(period, own) => props.onChange({ remindIn: own ? `${sign()}${period}` : period, remindFrom: today() })}
        />
      </Show>
      <p class="from" role="status">{when()} {last()}</p>
    </div>
  );
}

const NONE = "0m";
const TERMS = ["1m", "3m", "6m", "12m", "18m", "24m", "36m"];
const AHEAD = ["2w", "4w", "1m", "2m", "3m", "6m", "12m"];
const periods = (none: string, list: string[]): [string, string][] => [[NONE, none], ...list.map((id): [string, string] => [id, spellPeriod(id)])];
const ENDS: [id: string, label: string][] = [["any", t("At any time")], ["month", t("At the end of a month")], ["year", t("At the end of a year")], ["day", t("On a fixed day")]];
/** The day of the first debit that is known here, which the beginning of a contract is guessed from. */
function firstDebit(c: Contract) {
  const day = dayIn(c.from, c.day);
  const paid = state.bookings.findLast((b) => b.contract === c.name)?.day;
  return paid && paid < day ? paid : day;
}
/** How long a contract runs at least, how long before its end it has to be cancelled, and when it can end afterwards. */
export function NoticeWindow(props: { name: string }) {
  const contract = held(() => state.contracts, untrack(() => props.name));
  closeWithout(contract);
  const width = useWidth();
  const { busy, run } = useBusy();
  const text = untrack(() => contract()?.notice ?? "");
  const known = readNotice(text);
  const fixed = known?.end.includes("-") ? known.end : undefined;
  const stored = untrack(() => contract()?.start);
  const least = untrack(() => contract()?.term ?? 0);
  const [term, setTerm] = createSignal(least);
  const [start, setStart] = createSignal(stored ?? untrack(() => (contract() ? firstDebit(contract()!) : today())));
  const [guessed, setGuessed] = createSignal(!stored);
  const [first, last] = untrack(() => [[longAgo(), start()].sort()[0], [`${Number(today().slice(0, 4)) + 2}-12-31`, start()].sort()[1]]);
  const [ahead, setAhead] = createSignal(known?.ahead ?? "1m");
  const [end, setEnd] = createSignal(fixed ? "day" : (known?.end ?? "any"));
  const [day, setDay] = createSignal(fixed ?? "12-31");
  const terms = () => ({ notice: spellNotice({ ahead: ahead(), end: end() === "day" ? day() : end() }), term: term() || undefined, ...(!!term() && { start: start() }) });
  const leave = () => (width() === "phone" ? open({ kind: "contract", id: contract()!.name }) : close());
  const save = () => run(async () => { if (await patchContract(contract()!.id!, terms)) leave(); });
  const leaves = () => (term() ? t("When it can end after that") : t("When it can end"));
  const said = () => {
    const way = wayOut(terms());
    if (!way?.end || way.end === today()) return t("You can cancel at any time, there is no notice period.");
    if (way.often) return t("If you cancel today, the contract ends on {day}.", { day: farDay(way.end) });
    return t("You can cancel until {by}, and the contract then ends on {end}.", { by: farDay(way.by!), end: farDay(way.end) });
  };
  return (
    <SheetFrame title={t("Term and cancellation")} back={width() === "phone" ? leave : undefined} foot={<><Action label={t("Cancel")} glyph="IconClose" onClick={leave} /><Action label={t("Save")} glyph="IconSave" main disabled={busy()} onClick={save} /></>}>
      <div class="stack">
        <Show when={text && !known}><p class="from">{t("So far it says: {text}", { text })}</p></Show>
        <div class="labelled"><span class="cap">{t("Minimum term")}</span>
          <PeriodPick label={t("Minimum term")} list={periods(t("None"), TERMS)} units={["m"]} value={`${term()}m`} onChange={(period) => setTerm(parseInt(period))} />
        </div>
        <Show when={term()}>
          <div class="labelled">
            <DateWheels name={t("Start")} first={first} last={last} value={start()} onPick={(d) => { setGuessed(false); setStart(d); }} />
            <Show when={guessed()}><p class="from">{t("Estimated from the first debit. You can find the exact day in your contract.")}</p></Show>
          </div>
        </Show>
        <div class="labelled"><span class="cap">{t("Notice period")}</span>
          <PeriodPick label={t("Notice period")} list={periods(t("No notice period"), AHEAD)} units={["m", "w", "d"]} value={ahead()} onChange={setAhead} />
        </div>
        <div class="labelled"><span class="cap">{leaves()}</span>
          <Select label={leaves()} hideLabel width="fill" options={ENDS.map(([value, label]) => ({ value, label, glyph: () => <Glyph name="IconCalendar" size={16} /> }))} value={end()} onChange={setEnd} />
          <Show when={end() === "day"}><YearDayWheels name={leaves()} value={day()} onPick={setDay} /></Show>
        </div>
        <p class="note" role="status">{said()}</p>
      </div>
    </SheetFrame>
  );
}

export function CancelWindow(props: { name: string }) {
  const contract = held(() => state.contracts, untrack(() => props.name));
  closeWithout(contract);
  return <Show when={contract()}>{(c) => <Letter c={c()} />}</Show>;
}
/** Says when a contract ends or ended. */
const endLine = (month: string, past: Message, ahead: Message, name = "") => t(month < thisMonth() ? past : ahead, { month: farMonth(month), name });
function Letter(props: { c: Contract }) {
  const id = untrack(() => props.c.id!);
  const wide = useWidth();
  const mine = (key: keyof Me) => useAutosave(() => state.me[key], (text) => prefer({ me: { ...state.me, [key]: text } }));
  const [name, street, town] = [mine("name"), mine("street"), mine("town")];
  const customer = paperField(id, "customer");
  const way = () => wayOut(props.c) ?? {};
  const letter = () => write(props.c, { name: name.text(), street: street.text(), town: town.text() }, customer.text(), way());
  const ready = () => !!name.text().trim();
  const said = () => {
    const { by, end } = way();
    if (by) return t("Your cancellation has to reach {name} by {by}. The contract then ends on {end}.", { name: props.c.name, by: farDay(by), end: farDay(end!) });
    if (!end && props.c.until) return endLine(props.c.until, "The contract ended in {month}.", "The contract ends in {month}.");
    if (!end) return t("The notice period isn't noted here. It's best to look in your contract.");
    return end > today() ? t("You can cancel at any time. If you send it today, the contract ends around {day}.", { day: farDay(end) }) : t("You can cancel at any time, there is no notice period.");
  };
  const [step, setStep] = createSignal<"letter" | "end">("letter");
  const { busy, run } = useBusy();
  const toLetter = () => setStep("letter");
  const send = (until?: string) => run(async () => {
    if (!(await patchContract(id, () => ({ until }))) || !until) return;
    say(endLine(until, "{name} ended in {month}.", "{name} ends in {month}.", props.c.name));
    close();
  });
  const mark = (on: boolean) => {
    const until = on ? lastMonth(props.c) : undefined;
    if (on && !until) setStep("end");
    else void send(until);
  };
  /** The month of its last debit, before which it cannot have ended. */
  const first = () => state.bookings.find((b) => b.contract === props.c.name)?.day.slice(0, 7) ?? props.c.from;
  const year = () => Math.max(Number(first().slice(0, 4)), Number(thisMonth().slice(0, 4)));
  const parts = steps(step, (at) => (at === "end" ? {
    title: t("When does the contract end?"), back: toLetter, foot: <Action label={t("Back")} glyph="IconBack" onClick={toLetter} />,
    body: <MonthPick value={String(year())} first={first()} last={`${year() + 5}-12`} onPick={(month) => { if (!busy()) void send(month); }} />,
  } : {
    title: t("Prepare your cancellation"), back: wide() === "phone" ? () => open({ kind: "contract", id: props.c.name }) : undefined,
    foot: <><Action label={t("Save")} glyph="IconSave" disabled={!ready()} onClick={() => saveFile(`${t("Cancellation of {contract}", { contract: props.c.name })}.txt`, "text/plain", letter())} /><Action label={t("Copy")} glyph="IconCopy" main disabled={!ready()} onClick={() => toClipboard(letter(), t("The letter is copied."))} /></>,
    body: (
      <div class="stack">
        <p class={way().by && daysBetween(today(), way().by!) <= 60 ? "note warn" : "note"}>{said()}</p>
        <SavedField label={t("Your name")} field={name} /><SavedField label={t("Your street and number")} field={street} /><SavedField label={t("Your postcode and town")} field={town} />
        <SavedField label={t("Customer number")} hint={t("Customer number, if you have one")} field={customer} />
        <p class="letter-text" aria-label={t("Letter")}>{letter()}</p>
        <p class="from">{t("You have to send the letter yourself, by post, by email or through your customer account.")}</p>
        <div class="rows"><Switch label={t("It's been sent")} art="o-einschreiben" checked={!!props.c.until} onChange={mark} /></div>
      </div>
    ),
  }));
  return <SheetFrame steady title={parts().title!} at={step()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
