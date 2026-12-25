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
  const numbers = [customer.trim() && `Kundennummer ${customer.trim()}`, p.number?.trim() && `Vertragsnummer ${p.number.trim()}`].filter(Boolean).join(", ");
  const when = w.end && w.end > today() ? `zum ${farDay(w.end)}, ersatzweise zum nächstmöglichen Zeitpunkt` : "zum nächstmöglichen Zeitpunkt";
  const name = me.name.trim() || "Dein Name";
  return [
    lines(name, me.street, me.town), lines(p.company, p.street, p.town), farDay(today()), lines(`Kündigung ${c.name}`, numbers), "Guten Tag,",
    `hiermit kündige ich meinen Vertrag ${when}.`, "Bitte bestätigen Sie mir schriftlich, dass die Kündigung angekommen ist und wann der Vertrag endet.", `Mit freundlichen Grüßen\n${name}`,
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
      <h3 class="cap">Vertragsdaten</h3>
      {field("Kundennummer", "customer")}{field("Vertragsnummer", "number")}{field("Anbieter", "company")}{field("Straße und Nr.", "street")}{field("PLZ und Ort", "town")}
    </div>
  );
}

const BEFORE: Record<string, string> = { 7: "1 Woche vorher", 14: "2 Wochen vorher", "1m": "1 Monat vorher", "2m": "2 Monate vorher" };
const AFTER: Record<string, string> = { "1m": "In 1 Monat", "3m": "In 3 Monaten", "6m": "In 6 Monaten", "12m": "In 12 Monaten" };
export function Reminder(props: { c: Contract; onChange: (patch: Partial<Contract>) => void }) {
  const r = () => reminderOf(props.c);
  const sign = () => (r().by ? "-" : "+");
  const when = () => (r().sent ? `Die Erinnerung war am ${farDay(r().day)} dran.` : r().day <= today() ? "Die Mitteilung kommt gleich aufs Handy." : `Am ${farDay(r().day)} kommt eine Mitteilung aufs Handy.`);
  const last = () => (r().by ? `Kündigen kannst du bis ${farDay(r().by!)}.` : wayOut(props.c)?.often ? "Kündigen kannst du jederzeit." : "");
  return (
    <div class="labelled remind">
      <Show when={sign()} keyed>
        <PeriodPick
          label={r().by ? "Wie lange vorher die Erinnerung kommt" : "In welcher Zeit die Erinnerung kommt"} glyph="IconNotifications" units={["w", "d", "m"]} later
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
const ENDS: [id: string, label: string][] = [["any", "Jederzeit"], ["month", "Am Monatsende"], ["year", "Am Jahresende"], ["day", "An einem festen Tag"]];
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
  const leaves = () => (term() ? "Wann er danach enden kann" : "Wann er enden kann");
  const said = () => {
    const way = wayOut(terms());
    if (!way?.end || way.end === today()) return "Du kannst jederzeit kündigen, eine Frist gibt es nicht.";
    if (way.often) return `Kündigst du heute, endet der Vertrag am ${farDay(way.end)}.`;
    return `Kündigen kannst du bis ${farDay(way.by!)}, dann endet der Vertrag am ${farDay(way.end)}.`;
  };
  return (
    <SheetFrame title="Laufzeit und Kündigung" back={width() === "phone" ? leave : undefined} foot={<><Action label="Abbrechen" glyph="IconClose" onClick={leave} /><Action label="Speichern" glyph="IconSave" main disabled={busy()} onClick={save} /></>}>
      <div class="stack">
        <Show when={text && !known}><p class="from">Bisher steht hier: {text}</p></Show>
        <div class="labelled"><span class="cap">Mindestlaufzeit</span>
          <PeriodPick label="Mindestlaufzeit" list={periods("Keine", TERMS)} units={["m"]} value={`${term()}m`} onChange={(period) => setTerm(parseInt(period))} />
        </div>
        <Show when={term()}>
          <div class="labelled">
            <DateWheels name="Beginn" first={first} last={last} value={start()} onPick={(d) => { setGuessed(false); setStart(d); }} />
            <Show when={guessed()}><p class="from">Geschätzt nach der ersten Abbuchung. Den genauen Tag findest du im Vertrag.</p></Show>
          </div>
        </Show>
        <div class="labelled"><span class="cap">Kündigungsfrist</span>
          <PeriodPick label="Kündigungsfrist" list={periods("Keine Frist", AHEAD)} units={["m", "w", "d"]} value={ahead()} onChange={setAhead} />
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
const ends = (month: string) => `${month < thisMonth() ? "endete" : "endet"} im ${farMonth(month)}`;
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
    if (by) return `Bis ${farDay(by)} muss die Kündigung bei ${props.c.name} sein. Dann endet der Vertrag am ${farDay(end!)}.`;
    if (!end && props.c.until) return `Der Vertrag ${ends(props.c.until)}.`;
    if (!end) return "Die Frist steht hier nicht. Schau am besten in den Vertrag.";
    return end > today() ? `Du kannst jederzeit kündigen. Schickst du es heute ab, endet der Vertrag um den ${farDay(end)}.` : "Du kannst jederzeit kündigen, eine Frist gibt es nicht.";
  };
  const [step, setStep] = createSignal<"letter" | "end">("letter");
  const { busy, run } = useBusy();
  const toLetter = () => setStep("letter");
  const send = (until?: string) => run(async () => {
    if (!(await patchContract(id, () => ({ until }))) || !until) return;
    say(`${props.c.name} ${ends(until)}.`);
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
    title: "Wann endet der Vertrag?", back: toLetter, foot: <Action label="Zurück" glyph="IconBack" onClick={toLetter} />,
    body: <MonthPick value={String(year())} first={first()} last={`${year() + 5}-12`} onPick={(month) => { if (!busy()) void send(month); }} />,
  } : {
    title: "Kündigung vorbereiten", back: wide() === "phone" ? () => open({ kind: "contract", id: props.c.name }) : undefined,
    foot: <><Action label="Speichern" glyph="IconSave" disabled={!ready()} onClick={() => saveFile(`Kündigung ${props.c.name}.txt`, "text/plain", letter())} /><Action label="Kopieren" glyph="IconCopy" main disabled={!ready()} onClick={() => toClipboard(letter(), "Das Schreiben ist kopiert.")} /></>,
    body: (
      <div class="stack">
        <p class={way().by && daysBetween(today(), way().by!) <= 60 ? "note warn" : "note"}>{said()}</p>
        <SavedField label="Dein Name" field={name} /><SavedField label="Deine Straße und Nr." field={street} /><SavedField label="Deine PLZ und dein Ort" field={town} />
        <SavedField label="Kundennummer" hint="Kundennummer, wenn du sie hast" field={customer} />
        <p class="letter-text" aria-label="Schreiben">{letter()}</p>
        <p class="from">Abschicken musst du das Schreiben selbst, per Brief, E-Mail oder im Kundenkonto.</p>
        <div class="rows"><Switch label="Ist abgeschickt" art="o-einschreiben" checked={!!props.c.until} onChange={mark} /></div>
      </div>
    ),
  }));
  return <SheetFrame steady title={parts().title!} at={step()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
