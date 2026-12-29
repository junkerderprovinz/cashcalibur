import { For, Show, createMemo, createSignal, untrack, type Accessor, type JSX } from "solid-js";
import { NumberField } from "@glimstone/solid";
import { AccountTile } from "./bank-tile.tsx";
import { categoryWord, dayWord, editing } from "./booking-words.ts";
import { useBusy } from "./busy.ts";
import { today } from "./calendar.ts";
import { CategoryPick } from "./categories.tsx";
import { INCOME, type Booking, type Rhythm } from "./data.ts";
import { AmountInput, WriteRow } from "./fields.tsx";
import { joined, money, plainAmount, toNumber } from "./format.ts";
import { asOrder, told, type Said } from "./ki.ts";
import { Amount } from "./parts.tsx";
import { longAgo } from "./periods.ts";
import { heldBy } from "./persons.ts";
import { attachReceipt, pickReceipt, readReceipt, smaller } from "./receipt.tsx";
import { RHYTHMS, rhythmFor } from "./rhythm.ts";
import { act, actAll, state, type Place } from "./state.ts";
import { accountsAt, active, attempt, close, confided, isMine, ruleFor, say, sayDone, synced, worthOf } from "./store.ts";
import { Action, Row, Seg, SheetFrame, Tile, Typing, accountName, go, steps, type FrameParts } from "./ui.tsx";
import { Hearing, hears, useVoice } from "./voice.tsx";
import { DateWheels } from "./wheels.tsx";
import { ask, fromCents } from "./wire.ts";

const byHand = () => active().filter((a) => !synced(a) && !a.coins).sort((a, b) => Number(isMine(b)) - Number(isMine(a)));

const PickRow = (props: { name: string; glyph: string; value?: string; under?: string; onClick: () => void }) => (
  <Row name={props.name} tile={<Tile glyph={props.glyph} />} value={<Show when={props.value} fallback={<span class="missing">Auswählen</span>}>{props.value}</Show>} under={props.under} onClick={() => props.onClick()} />
);

const back = (home: () => void) => <Action label="Zurück" glyph="IconBack" onClick={home} />;
function categoryStep(value: Place | null, home: () => void, onPick: (p: Place) => void, which: { income?: boolean; only?: string } = {}): FrameParts {
  return { title: "Welche Kategorie?", back: home, foot: back(home), body: <CategoryPick {...which} value={value} onPick={(p) => { onPick(p); home(); }} /> };
}
/** Only accounts without a connection can be chosen, the others get their bookings from the bank. */
function accountStep(value: string | null, home: () => void, onPick: (id: string) => void): FrameParts {
  const others = () => state.banks.map((b) => b.name).filter((name) => accountsAt(name).some((a) => !a.coins));
  return { title: "Welches Konto?", back: home, foot: back(home), body: (
    <div class="stack">
      <Show when={byHand().length} fallback={<><p class="said">Von Hand trägst du auf ein eigenes Konto ein, etwa Bargeld. Das legst du bei den Konten an.</p><Action label="Zu den Konten" glyph="IconWallet" wide onClick={() => { close(); go("vermoegen"); }} /></>}>
        <div class="rows"><For each={byHand()}>{(a) => <Row name={a.name} sub={heldBy(a)} tile={<AccountTile a={a} />} value={money(worthOf(a))} plain picked={a.id === value} onClick={() => { onPick(a.id); home(); }} />}</For></div>
      </Show>
      <Show when={others().length}><p class="from">{joined(others())} {others().length === 1 ? "liefert" : "liefern"} die Buchungen selbst.</p></Show>
    </div>
  ) };
}
function dayStep(value: Accessor<string>, home: () => void, onPick: (day: string) => void): FrameParts {
  const last = untrack(() => (value() > today() ? value() : today()));
  return { title: "An welchem Tag?", back: home, body: <DateWheels name="Tag" value={value()} first={longAgo()} last={last} onPick={onPick} />, foot: (
    <>
      <Show when={value() !== today()}><Action label="Heute" glyph="IconCalendar" onClick={() => onPick(today())} /></Show>
      <Action label="Fertig" glyph="IconCheck" main onClick={home} />
    </>
  ) };
}

type EditStep = "edit" | "edit-category" | "edit-account" | "edit-day";
/** Changes what somebody entered by hand. */
export function useEdit(b: Accessor<Booking>, done: () => void) {
  const [at, setAt] = createSignal<EditStep>("edit");
  const [amount, setAmount] = createSignal("");
  const [name, setName] = createSignal("");
  const [place, setPlace] = createSignal<Place | null>(null);
  const [day, setDay] = createSignal("");
  const [account, setAccount] = createSignal("");
  const { busy, run } = useBusy();
  const home = () => setAt("edit");
  const fill = () => { const { category, sub } = b(); setAmount(plainAmount(Math.abs(b().amount))); setName(b().name); setPlace(category ? { category, sub } : null); setDay(b().day); setAccount(b().account); home(); };
  const save = () => run(async () => {
    if (!(await attempt(actAll(editing(b(), { name: name(), amount: toNumber(amount()), day: day(), account: account() }, place())).then(() => true)))) return;
    done();
    sayDone(`${name().trim()} ist geändert.`);
  });
  const form = (): FrameParts => ({ back: done, body: (
    <div class="stack">
      <Show when={b().split} fallback={<AmountInput label="Betrag" value={amount()} onChange={setAmount} />}>
        <Amount b={b()} />
        <p class="note">Den Betrag kannst du ändern, sobald die Teile wieder zusammengefügt sind.</p>
      </Show>
      <div class="rows entry">
        <WriteRow label={b().amount < 0 ? "Wofür" : "Woher"} glyph="IconNote" hint="Name" value={name()} onChange={setName} />
        <Show when={!b().refundOf && !b().route}><PickRow name="Kategorie" glyph="IconPie" value={place()?.sub ?? place()?.category} onClick={() => setAt("edit-category")} /></Show>
        <PickRow name="Konto" glyph="IconWallet" value={accountName(account())} onClick={() => setAt("edit-account")} />
        <PickRow name="Tag" glyph="IconCalendar" value={dayWord(day())} onClick={() => setAt("edit-day")} />
      </div>
    </div>
  ), foot: (
    <>
      <Action label="Abbrechen" glyph="IconClose" onClick={done} />
      <Action label="Speichern" glyph="IconSave" main disabled={busy() || !(toNumber(amount()) > 0) || !name().trim()} onClick={save} />
    </>
  ) });
  const parts = (): FrameParts => {
    switch (at()) {
      case "edit-category": return categoryStep(place(), home, setPlace, { income: true });
      case "edit-account": return accountStep(account(), home, setAccount);
      case "edit-day": return dayStep(day, home, setDay);
      default: return form();
    }
  };
  return { fill, at, parts: () => ({ at: at(), ...parts() }) };
}

type AddStep = "category" | "account" | "day" | "often";
export function AddSheet(props: { monthly?: boolean; account?: string }) {
  const [step, setStep] = createSignal<AddStep | null>(null);
  const [account, setAccount] = createSignal(untrack(() => props.account) ?? byHand()[0]?.id ?? null);
  const [amount, setAmount] = createSignal("");
  const [name, setName] = createSignal("");
  const [place, setPlace] = createSignal<Place | null>(null);
  const [kind, setKind] = createSignal("out");
  const [each, setEach] = createSignal<Rhythm | 0>(untrack(() => props.monthly) ? 1 : 0);
  const [auto, setAuto] = createSignal(false);
  const [picked, setDay] = createSignal<string>();
  const day = () => picked() ?? today();
  const [dictated, setDictated] = createSignal(false);
  const [paper, setPaper] = createSignal<"read" | "kept">();
  const [photo, setPhoto] = createSignal<Blob>();
  const thinking = useBusy();
  const reading = useBusy();
  const saving = useBusy();
  const home = () => setStep(null);
  const out = () => kind() === "out";
  const value = () => toNumber(amount());

  const shoot = (file: File) => reading.run(async () => {
    const small = await smaller(file);
    const id = account();
    const seen = confided({ account: id }) ? await readReceipt(small, id ? { account: id } : {}) : undefined;
    setPhoto(small);
    setPaper(seen ? "read" : "kept");
    if (!seen) return;
    if (seen.total) setAmount(plainAmount(seen.total / 100));
    if (seen.shop) setName(seen.shop);
    if (seen.place) setPlace(seen.place);
    if (seen.day) setDay(seen.day);
    setAuto(false);
  });
  const voice = useVoice((text) => thinking.run(async () => {
    const said = await attempt(ask<Said>("POST", "ki/ask", { question: asOrder(text) }));
    if (!said) return;
    const { entry: e } = fromCents(said);
    if (!e) return say(told(said).text || "Das habe ich nicht verstanden.");
    setDictated(true);
    setKind(e.amount < 0 ? "out" : "in");
    setAmount(plainAmount(Math.abs(e.amount)));
    setName(e.name ?? "");
    setPlace(e.category ? { category: e.category, sub: e.sub } : null);
    setAuto(false);
    if (!props.account) setAccount(e.account);
    setDay(e.day);
  }));
  const rename = (v: string) => {
    setName(v);
    if (!out() || (place() && !auto())) return;
    const rule = v.trim().length > 2 ? ruleFor(v.trim()) : undefined;
    setPlace(rule ? { category: rule.category, sub: rule.sub } : null);
    setAuto(!!rule);
  };
  const save = () => saving.run(async () => {
    const category = out() ? place()!.category : INCOME;
    const title = name().trim() || (out() ? category : "Einnahme");
    const sum = money(value());
    const every = out() ? each() : 0;
    const id = account()!;
    const booking = { do: "addBooking", name: title, amount: out() ? -value() : value(), category, sub: place()?.sub, account: id, day: day(), contract: every ? title : undefined };
    const contract = { name: title, amount: value(), day: Number(day().slice(8)), category, sub: place()?.sub, from: day().slice(0, 7), every, notice: "", remind: false };
    const added = await attempt(every ? actAll<[null, string]>([{ do: "putContract", was: null, contract }, booking]).then((done) => done[1]) : act<string>(booking));
    if (!added) return;
    // Without its photo the booking still stands, and the reason has been said.
    const whole = !out() || !photo() || (await attachReceipt(added, photo()!));
    close();
    if (whole) say(`${title} ist mit ${sum} bei ${accountName(id)} eingetragen.`);
  });
  const rhythms = (): [Rhythm, string][] => [...(props.monthly ? [] : [[0, "Einmal"] as [Rhythm, string]]), ...RHYTHMS.map(([n, label]): [Rhythm, string] => [n, label])];
  const receipt = () => (reading.busy() ? "Wird gelesen" : paper() ? "Angehängt" : "Fotografieren");
  const foot = (): JSX.Element => (
    <Show when={voice.heard() === null} fallback={<Hearing heard={voice.heard()!} onStop={voice.stop} />}>
      <Show when={!thinking.busy()} fallback={<Typing />}>
        <Action label="Abbrechen" glyph="IconClose" onClick={close} />
        <Show when={hears && !props.monthly && out() && state.ki.on && state.ki.entry}><Action label="Diktieren" glyph="IconMic" class="at-voice" onClick={voice.start} /></Show>
        <Action label="Eintragen" glyph="IconSave" main disabled={!(value() > 0) || (out() && !place()) || !account() || reading.busy() || saving.busy()} onClick={save} />
      </Show>
    </Show>
  );
  const form = (): FrameParts => ({ foot: foot(), body: (
    <div class="stack">
      <Show when={dictated()}><p class="note ok" role="status">Aus deinem Diktat übernommen. Schau kurz drüber, bevor du es einträgst.</p></Show>
      <AmountInput label="Betrag" value={amount()} onChange={setAmount} />
      <Show when={!props.monthly}><Seg label="Art" items={[["out", "Ausgabe"], ["in", "Einnahme"]]} value={kind()} onChange={(k) => { setKind(k); setPlace(null); setAuto(false); }} /></Show>
      <div class="rows entry">
        <WriteRow label={out() ? "Wofür" : "Woher"} glyph="IconNote" hint={out() ? "Etwa Bäckerei" : "Etwa Flohmarkt"} value={name()} onChange={rename} />
        <PickRow name="Kategorie" glyph="IconPie" value={categoryWord(place(), out())} under={auto() ? "aus deinen Regeln" : undefined} onClick={() => setStep("category")} />
        <PickRow name="Konto" glyph="IconWallet" value={account() ? accountName(account()!) : undefined} onClick={() => setStep("account")} />
        <PickRow name="Tag" glyph="IconCalendar" value={dayWord(day())} onClick={() => setStep("day")} />
        <Show when={out()}><PickRow name="Wie oft" glyph="IconSync" value={each() ? rhythmFor(each())[1] : "Einmal"} onClick={() => setStep("often")} /></Show>
        <Show when={!props.monthly && out() && state.ki.on && state.ki.receipts}>
          <Row class="at-receipt" name="Kassenzettel" tile={<Tile glyph="IconReceipt" />} value={<span role="status">{receipt()}</span>} under={paper() === "read" && !reading.busy() ? "und gelesen" : undefined} onClick={() => { if (!reading.busy()) void pickReceipt("camera", shoot); }} />
        </Show>
      </div>
    </div>
  ) });
  const at = createMemo(() => step() ?? (dictated() ? "told" : "form"));
  const parts = steps(at, (now): FrameParts => {
    switch (now) {
      case "category": return categoryStep(place(), home, (p) => { setPlace(p); setAuto(false); }, { only: out() ? undefined : INCOME });
      case "account": return accountStep(account(), home, setAccount);
      case "day": return dayStep(day, home, setDay);
      case "often": return { title: "Wie oft?", back: home, foot: back(home), body: (
        <div class="stack">
          <div class="rows"><For each={rhythms()}>{([n, label]) => <Row name={label} plain picked={n === each()} onClick={() => { setEach(n); home(); }} />}</For></div>
          <div class="labelled"><span class="cap">Eigener Abstand</span>
            <div class="ownpick"><NumberField aria-label="Eigener Abstand in Monaten" min={1} max={60} inputMode="numeric" unit="Monate" value={each() || ""} onChange={(e) => { const n = Math.min(60, Math.floor(Number(e.currentTarget.value))); if (n > 0) setEach(n); }} /></div>
          </div>
        </div>
      ) };
      default: return form();
    }
  });
  return <SheetFrame steady title={parts().title ?? (props.monthly ? "Vertrag eintragen" : "Buchung eintragen")} at={at()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
