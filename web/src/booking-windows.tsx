import { For, Show, createMemo, createSignal, onCleanup, untrack, type Accessor, type JSX } from "solid-js";
import { Select } from "@glimstone/solid/Select";
import { useBusy } from "./busy.ts";
import { history, thisMonth, today } from "./calendar.ts";
import type { Kind } from "./catalog.ts";
import { ArtGrid, CategoryPick, count } from "./categories.tsx";
import { INCOME, perMonth, type Art, type Booking, type Rhythm } from "./data.ts";
import { AmountInput, Field, SymbolButton } from "./fields.tsx";
import { daysBetween, euros, longDay, money, monthName, monthShort, plainAmount, shortDay, signed, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { goalStep } from "./goals.tsx";
import { told, type Said } from "./ki.ts";
import { Ties, useLink, useSplit } from "./parts.tsx";
import { longAgo } from "./periods.ts";
import { pictureOf } from "./pictures.ts";
import { projectStep } from "./projects.tsx";
import { attachReceipt, pickReceipt, readReceipt, smaller, useReceipt } from "./receipt.tsx";
import { RHYTHMS } from "./rhythm.ts";
import { fedBy, standingOf } from "./standing.ts";
import { act, actAll, set, state, type Filter, type Place } from "./state.ts";
import { active, attempt, bookingOf, close, closeWithout, due, free, ideaOf, nameOfBooking, noteOf, open, patchBooking, payday, related, routeOf, ruleFor, say, sortBooking, synced, tell } from "./store.ts";
import { Action, CategoryTile, Facts, Row, Seg, SheetFrame, Switch, Tile, Typing, accountName, go, steps, type FrameParts } from "./ui.tsx";
import { Hearing, hears, useVoice } from "./voice.tsx";
import { DateWheels } from "./wheels.tsx";
import { ask, fromCents } from "./wire.ts";

/** A day without its weekday. */
const plainDay = (iso: string) => longDay(iso).replace(/^\S+ /, "");
/** What a kind of category never is, whatever somebody sets. */
const NO_SPENDING: Record<Kind, string> = { in: "Einnahmen zählen nie als Ausgabe.", save: "Was du zurücklegst, zählt nie als Ausgabe.", move: "Umbuchungen zählen nie als Ausgabe." };

type Frame = (p: Accessor<FrameParts>) => JSX.Element;
export function BookingBody(props: { id: string; frame: Frame }) {
  closeWithout(() => state.sheet?.kind !== "booking" || bookingOf(props.id));
  return <Show when={bookingOf(props.id)}>{(b) => <BookingSteps b={b} frame={props.frame} />}</Show>;
}
type Step = "choose" | "picked" | "art" | "project" | "receipt" | "goal" | "split" | "link" | "edit";
function BookingSteps(props: { b: Accessor<Booking>; frame: Frame }) {
  const b = () => props.b();
  const [step, setStep] = createSignal<Step | null>(null);
  const [picked, setPicked] = createSignal<Place>();
  const { busy, run } = useBusy();
  const home = () => setStep(null);
  const split = useSplit(b, home);
  const link = useLink(b, home);
  const receipt = useReceipt(b, home);
  const edit = useEdit(b, home);
  const steady = createMemo(() => standingOf(b()));
  const at = createMemo(() => {
    const now = step();
    if (now === "split") return split.at();
    if (now === "receipt") return receipt.at();
    if (now && (now !== "goal" || steady())) return now;
    return b().fix ? "fix" : b().category ? "main" : "open";
  });
  const project = () => state.projects.find((p) => p.id === b().project);
  const category = () => state.categories.find((c) => c.name === b().category);
  const kind = () => category()?.kind;
  const art = () => pictureOf(b()) ?? category()?.subs.find((s) => s.name === b().sub)?.art ?? category()?.art ?? "z-fragezeichen";
  const fed = () => (steady() ? fedBy(steady()!.key).map((g) => g.name) : []);
  /** This booking and those like it. A transfer is there once on each account and counts once. */
  const alike = createMemo(() => { const own = b(); return [own, ...related(own)].filter((x) => !own.route || (routeOf(x) === routeOf(own) && (x.amount < 0) === (own.amount < 0))); });
  const since = () => monthName(alike().reduce((d, x) => (x.day < d ? x.day : d), b().day).slice(0, 7));
  const put = (place: Place, always: boolean) => run(async () => { if (await sortBooking(b().id, place, always)) home(); });
  const pick = (p: Place) => {
    if (busy()) return;
    if (p.category === b().category && p.sub === b().sub) return home();
    if (b().route || alike().length === 1) return void put(p, !b().route && !!b().name);
    setPicked(p);
    setStep("picked");
  };
  const paint = async (picture: Art | null) => { if (await patchBooking(b().id, { art: picture })) home(); };
  const ties = () => <Ties b={b()} onSplit={() => setStep("split")} onLink={() => setStep("link")} />;
  const byHand = () => (
    <Show when={b().own}>
      <div class="acts at-own">
        <Action label="Löschen" ask="Wirklich löschen?" glyph="IconTrash" disabled={busy()} onClick={drop} />
        <Action label="Bearbeiten" glyph="IconPencil" onClick={() => { edit.fill(); setStep("edit"); }} />
      </div>
    </Show>
  );
  const drop = () => run(async () => {
    const name = nameOfBooking(b());
    if (await tell({ do: "deleteBooking", id: b().id })) say(`${name} ist gelöscht.`);
  });
  const back = () => <Action label="Zurück" glyph="IconBack" onClick={home} />;

  const choosing = (loose: boolean): FrameParts => ({ at: "choose", back: loose ? undefined : home, foot: loose ? undefined : back(), body: (
    <div class="stack">
      <Show when={loose}><Amount b={b()} /></Show>
      <Show when={ideaOf(b())}>{(idea) => <Row name={`Gehört das zu ${idea().sub ?? idea().category}?`} sub={idea().sub ? `Vorschlag deiner KI, ${idea().category}` : "Vorschlag deiner KI"} tile={<CategoryTile name={idea().category} sub={idea().sub} />} end={<Action label="Ja" glyph="IconCheck" disabled={busy()} onClick={() => put(idea(), true)} />} />}</Show>
      <CategoryPick income value={b().category ? { category: b().category!, sub: b().sub } : null} onNew={() => open({ kind: "category", assign: b().id })} onPick={pick} />
      <Show when={loose}>{ties()}{byHand()}</Show>
    </div>
  ) });
  const main = (): FrameParts => ({ body: (
    <div class="stack">
      <Show when={!b().route}><SymbolButton art={art()} onClick={() => setStep("art")} /></Show>
      <Amount b={b()} />
      <Show when={b().amount > 0 && !kind()}><p class="note">Geld zurück. Der Betrag wird bei {b().category} abgezogen.</p></Show>
      <div class="rows">
        <Row class="at-place" name={b().sub ?? b().category} sub={b().sub ? b().category : "Kategorie"} tile={<CategoryTile name={b().category} sub={b().sub} />} onClick={() => setStep("choose")} />
        <Show when={b().contract}>{(name) => <Row name="Zum Vertrag" tile={<Tile art="y-vertrag" />} onClick={() => open({ kind: "contract", id: name() })} />}</Show>
        <Switch label="Zählt als Ausgabe" art="b-kasse" checked={!b().aside && !kind()} onChange={(on) => (kind() ? say(NO_SPENDING[kind()!]) : patchBooking(b().id, { aside: !on }))} />
      </div>
      {ties()}
      <Show when={b().amount < 0 && !b().route}>
        <div class="rows">
          <Row class="at-project" name={project()?.name ?? "Sammlung"} sub={project() ? "Sammlung" : "Etwa eine Reise, eine Feier oder ein Umbau"} tile={<Tile art={project()?.art ?? "h-muenzalbum"} />} onClick={() => setStep("project")} />
          <Row class="at-receipt" name="Kassenzettel" sub={b().receipt ? "Ist angehängt" : "Foto anhängen"} tile={<Tile art="beleg" />} onClick={() => setStep("receipt")} />
        </div>
      </Show>
      <Show when={steady()}><div class="rows"><Row class="at-goal" name="Sparziel" sub={fed().length ? `Zählt zu ${fed().join(" und ")}` : "Jeden Monat zu einem Ziel zählen"} tile={<Tile art="z-zielscheibe" />} onClick={() => setStep("goal")} /></div></Show>
      <NoteField b={b()} />
      <Show when={alike().length > 1}><p class="from">{b().route ? `${alike().length} Umbuchungen` : `${alike().length} Buchungen von ${b().name}`} seit {since()}</p></Show>
      {byHand()}
    </div>
  ) });
  const parts = steps(at, (now): FrameParts => {
    switch (now) {
      case "project": return projectStep(b(), home);
      case "goal": return goalStep(steady()!, home);
      case "link": return link();
      case "edit": return edit.parts();
      case "split": case "split-pick": return split.parts();
      case "receipt": case "receipt-new": return receipt.parts();
      case "art": return { at: "art", back: home, body: <ArtGrid value={art()} onPick={paint} hint="Zum Beispiel Peru oder Kino" />, foot: <>{back()}<Show when={b().art}><Action label="Zurücksetzen" glyph="IconUndo" onClick={() => paint(null)} /></Show></> };
      case "picked": {
        const place = picked()!;
        return {
          at: "picked", back: () => setStep(b().category ? "choose" : null),
          body: (
            <div class="stack">
              <p class="said">Sollen alle Buchungen von {b().name} zu {place.sub ?? place.category} zählen?</p>
              <div class="rows"><Row name={place.sub ?? place.category} sub={place.sub ? place.category : undefined} tile={<CategoryTile name={place.category} sub={place.sub} />} value={count(alike().length)} /></div>
            </div>
          ),
          foot: <><Action label="Nur diese" glyph="IconCheck" disabled={busy()} onClick={() => put(place, false)} /><Action label="Alle" glyph="IconConfirm" main disabled={busy()} onClick={() => put(place, true)} /></>,
        };
      }
      case "fix": return { body: (
        <div class="stack">
          <Amount b={b()} />
          <p class="note">Damit stimmt der Stand wieder mit dem überein, was wirklich da war.</p>
          <Show when={b().amount < 0}><div class="rows"><Switch label="Zählt als Ausgabe" art="b-kasse" checked={false} onChange={() => patchBooking(b().id, { aside: false, fix: false })} /></div></Show>
          <NoteField b={b()} />
        </div>
      ) };
      case "choose": return choosing(false);
      case "open": return choosing(true);
      default: return main();
    }
  });
  return props.frame(parts);
}
/** Changes what somebody entered by hand. */
function useEdit(b: Accessor<Booking>, done: () => void) {
  const [amount, setAmount] = createSignal("");
  const [name, setName] = createSignal("");
  const [day, setDay] = createSignal("");
  const [account, setAccount] = createSignal("");
  const { busy, run } = useBusy();
  const fill = () => { setAmount(plainAmount(Math.abs(b().amount))); setName(b().name); setDay(b().day); setAccount(b().account); };
  const save = () => run(async () => {
    if (await tell({ do: "editBooking", id: b().id, name: name(), amount: toNumber(amount()), day: day(), account: account() })) done();
  });
  const parts = (): FrameParts => ({ at: "edit", back: done, body: (
    <div class="stack">
      <Show when={b().split} fallback={<AmountInput label="Betrag" value={amount()} onChange={setAmount} />}>
        <Amount b={b()} />
        <p class="note">Den Betrag kannst du ändern, sobald die Teile wieder zusammengefügt sind.</p>
      </Show>
      <Field label={b().amount < 0 ? "Wofür" : "Woher"} value={name()} onChange={setName} />
      <DateWheels name="Tag" value={day()} first={longAgo()} last={b().day > today() ? b().day : today()} onPick={setDay} />
      <AccountPick value={account()} onPick={setAccount} />
    </div>
  ), foot: (
    <>
      <Action label="Abbrechen" glyph="IconClose" onClick={done} />
      <Action label="Speichern" glyph="IconSave" main disabled={busy() || !(toNumber(amount()) > 0) || !name().trim()} onClick={save} />
    </>
  ) });
  return { fill, parts };
}
const PAUSE = 600;
/** What the user writes wins over what the assistant took from the bank's text. */
export function NoteField(props: { b: Booking }) {
  // Firefox lets a field go without a blur when its window closes, so the rest is saved on the way out.
  const id = untrack(() => props.b.id);
  const [typed, setTyped] = createSignal<string>();
  const note = createMemo(() => noteOf(props.b));
  let sent = untrack(() => note().text);
  let timer = 0;
  const save = async () => {
    clearTimeout(timer);
    const text = untrack(typed);
    if (text === undefined || text === sent) return;
    const before = sent;
    sent = text;
    if (!(await patchBooking(id, { note: text }))) sent = before;
  };
  const type = (text: string) => { setTyped(text); clearTimeout(timer); timer = window.setTimeout(save, PAUSE); };
  onCleanup(save);
  const ki = () => note().ki && typed() === undefined;
  return (
    <div class="labelled">
      <label class="field"><Glyph name={ki() ? "IconKi" : "IconNote"} size={18} /><input aria-label="Notiz" placeholder="Notiz, etwa Kopfhörer" autocomplete="off" value={typed() ?? note().text} onInput={(e) => type(e.currentTarget.value)} onBlur={save} /></label>
      <Show when={props.b.purpose}><p class="from">{ki() ? "Von deiner KI aus dem Verwendungszweck" : "Verwendungszweck"}: {props.b.purpose}</p></Show>
    </div>
  );
}
const Amount = (props: { b: Booking }) => (
  <div class="head"><p class="big glim-num">{signed(props.b.amount)}</p><p class="quiet">{longDay(props.b.day)}, {routeOf(props.b) ?? accountName(props.b.account)}</p></div>
);

const list = (names: string[]) => new Intl.ListFormat("de").format(names);
export function FreeSheet() {
  const f = createMemo(free);
  const paid = () => payday().amount > 0;
  const reserved = () => state.contracts.filter((c) => c.reserve && (c.every ?? 1) > 1);
  /** What else there is, by name while that stays short. */
  const others = () => { const names = active().filter((a) => a.name !== f().from).map((a) => a.name); return names.length > 3 ? "Deine anderen Konten" : list(names); };
  return (
    <SheetFrame title="So kommt der Betrag zustande">
      <p class="said">Von deinem Kontostand gehen die Verträge ab, die noch vor dem {paid() ? "Gehalt" : "Monatsende"} am {shortDay(payday().day)} abgebucht werden. Was dann bleibt, kannst du ausgeben.</p>
      <Facts list={[[`Stand ${f().from ?? "Konto"}`, money(f().balance)], ...due().map((b): [string, string] => [`${b.name}, ${shortDay(b.day)}`, signed(b.amount)]), ...reserved().map((c): [string, string] => [`Für ${c.name} zurückgelegt`, signed(-perMonth(c))]), ["Bleibt zum Ausgeben", <strong>{money(f().left)}</strong>], [`Verteilt auf ${f().days === 1 ? "1 Tag" : `${f().days} Tage`}`, `${money(f().perDay)} am Tag`]]} />
      <p class="note">Gibst du weiter so viel aus wie bisher im {monthName(thisMonth())}, sind am {paid() ? "Zahltag" : "Monatsende"} noch etwa {euros(f().atPayday)} da.{others() && ` ${others()} ${active().length === 2 ? "zählt" : "zählen"} hier nicht mit.`}</p>
    </SheetFrame>
  );
}

/** What a day ahead brings: the salary, or a payment that is not a contract. */
export function ComingSheet(props: { id: string }) {
  const coming = () => state.upcoming.find((x) => x.id === props.id);
  closeWithout(coming);
  return (
    <Show when={coming()}>
      {(b) => {
        const past = () => state.bookings.filter((x) => x.name === b().name && x.account === b().account).slice(0, 3);
        const n = () => daysBetween(today(), b().day);
        return (
          <SheetFrame title={b().name}>
            <div class="stack">
              <div class="head"><p class="big glim-num">{signed(b().amount)}</p><p class="quiet">{longDay(b().day)}, {n() <= 0 ? "heute" : n() === 1 ? "morgen" : `in ${n()} Tagen`}</p></div>
              <Facts list={[["Konto", accountName(b().account)], ["Kategorie", b().sub ?? b().category ?? "Ohne Kategorie"]]} />
              <Show when={past().length}><h3 class="cap">Zuletzt</h3><Facts list={past().map((x) => [plainDay(x.day), signed(x.amount)])} /></Show>
            </div>
          </SheetFrame>
        );
      }}
    </Show>
  );
}

const byHand = () => active().filter((a) => !synced(a) && !a.coins);
/** Only accounts without a connection can be chosen, the others get their bookings from the bank. */
export function AccountPick(props: { value: string | null; onPick: (id: string) => void }) {
  const others = () => state.banks.map((b) => b.name).filter((name) => active().some((a) => a.bank === name && !a.coins));
  return (
    <div class="labelled">
      <span class="cap">Konto</span>
      <Show when={byHand().length} fallback={<><p class="said">Von Hand trägst du auf ein eigenes Konto ein, etwa Bargeld. Das legst du bei den Konten an.</p><Action label="Zu den Konten" glyph="IconWallet" wide onClick={() => { close(); go("vermoegen"); }} /></>}>
        <div class="chips" role="radiogroup" aria-label="Konto">
          <For each={byHand()}>{(a) => <button type="button" role="radio" aria-checked={props.value === a.id} class="chip" onClick={() => props.onPick(a.id)}>{a.name}</button>}</For>
        </div>
      </Show>
      <Show when={others().length}><p class="from">{list(others())} {others().length === 1 ? "liefert" : "liefern"} die Buchungen selbst.</p></Show>
    </div>
  );
}

/** Whoever dictates says what to enter, and the assistant takes a sentence as such only when it starts like an order. */
const asOrder = (text: string) => (/^(trag|buch|notier|schreib)/i.test(text) ? text : `Trag ${text} ein`);
export function AddSheet(props: { monthly?: boolean; account?: string }) {
  const [account, setAccount] = createSignal(untrack(() => props.account) ?? byHand()[0]?.id ?? null);
  const [amount, setAmount] = createSignal("");
  const [name, setName] = createSignal("");
  const [place, setPlace] = createSignal<Place | null>(null);
  const [kind, setKind] = createSignal("out");
  const [each, setEach] = createSignal(untrack(() => props.monthly) ? "1" : "0");
  const [auto, setAuto] = createSignal(false);
  const [picked, setDay] = createSignal<string>();
  const day = () => picked() ?? today();
  const [dictated, setDictated] = createSignal(false);
  const [paper, setPaper] = createSignal<"read" | "kept">();
  const [photo, setPhoto] = createSignal<Blob>();
  const thinking = useBusy();
  const reading = useBusy();
  const saving = useBusy();
  const out = () => kind() === "out";
  const value = () => toNumber(amount());

  const shoot = (file: File) => reading.run(async () => {
    const small = await smaller(file);
    const seen = await readReceipt(small);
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
    setAccount(e.account);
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
    const every = out() ? (Number(each()) as Rhythm | 0) : 0;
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
  const rhythms = (): [string, string][] => [...(props.monthly ? [] : [["0", "Einmal"] as [string, string]]), ...RHYTHMS.map(([n, label]): [string, string] => [String(n), label])];
  const foot = () => (
    <Show when={voice.heard() === null} fallback={<Hearing heard={voice.heard()!} onStop={voice.stop} />}>
      <Show when={!thinking.busy()} fallback={<Typing />}>
        <Action label="Abbrechen" glyph="IconClose" onClick={close} />
        <Show when={hears && !props.monthly && out() && state.ki.on && state.ki.entry}><Action label="Diktieren" glyph="IconMic" class="at-voice" onClick={voice.start} /></Show>
        <Action label="Eintragen" glyph="IconSave" main disabled={!(value() > 0) || (out() && !place()) || !account() || reading.busy() || saving.busy()} onClick={save} />
      </Show>
    </Show>
  );
  return (
    <SheetFrame steady title={props.monthly ? "Vertrag eintragen" : "Buchung eintragen"} at={dictated() ? "told" : "form"} foot={foot()}>
      <div class="stack">
        <Show when={dictated()}><p class="note ok" role="status">Aus deinem Diktat übernommen. Schau kurz drüber, bevor du es einträgst.</p></Show>
        <AmountInput label="Betrag" value={amount()} onChange={setAmount} />
        <Show when={!props.monthly}><Seg label="Art" items={[["out", "Ausgabe"], ["in", "Einnahme"]]} value={kind()} onChange={(k) => { setKind(k); setPlace(null); }} /></Show>
        <label class="field"><input aria-label="Name" autocomplete="off" placeholder={out() ? "Wofür" : "Woher"} value={name()} onInput={(e) => rename(e.currentTarget.value)} /></label>
        <Show when={!props.monthly && out() && state.ki.on && state.ki.receipts}>
          <Show when={!reading.busy()} fallback={<Typing />}>
            <Show when={paper()} fallback={<Action label="Kassenzettel fotografieren" glyph="IconFileImage" wide onClick={() => pickReceipt("camera", shoot)} />}>
              <p class="note ok" role="status">{paper() === "read" && "Vom Kassenzettel gelesen. "}Das Foto hängt gleich mit an der Buchung.</p>
            </Show>
          </Show>
        </Show>
        <Show when={day() !== today()}><div class="chips"><button type="button" class="chip" aria-label={`${shortDay(day())}, auf heute ändern`} title="Auf heute ändern" onClick={() => setDay()}>{shortDay(day())}<Glyph name="IconClose" size={12} /></button></div></Show>
        <Show when={auto() && place()}><p class="from">Die Kategorie kommt aus deinen Regeln.</p></Show>
        <AccountPick value={account()} onPick={setAccount} />
        <Show when={out()} fallback={<CategoryPick live only={INCOME} value={place()} onPick={setPlace} />}>
          <Show when={(auto() && place()?.category) || "frei"} keyed>{(_) => <CategoryPick live value={place()} onPick={(p) => { setPlace(p); setAuto(false); }} />}</Show>
          <Select label="Wie oft" hideLabel width="fill" options={rhythms().map(([v, label]) => ({ value: v, label, glyph: () => <Glyph name="IconCalendar" size={16} /> }))} value={each()} onChange={setEach} />
        </Show>
      </div>
    </SheetFrame>
  );
}

export function FilterSheet() {
  const [y, setY] = createSignal(untrack(() => (state.filter.month ?? thisMonth()).slice(0, 4)));
  const subs = () => state.categories.find((c) => c.name === state.filter.category)?.subs.map((s) => s.name) ?? [];
  const put = (patch: Filter) => set({ filter: { ...state.filter, ...patch } });
  const chip = (label: string, on: () => boolean, click: () => void) => <button type="button" class="chip" aria-pressed={on()} onClick={click}>{label}</button>;
  const turn = (by: number, name: string, glyph: string, off: () => boolean) => <button type="button" class="icon" aria-label={name} title={name} disabled={off()} onClick={() => setY(String(Number(y()) + by))}><Glyph name={glyph} size={18} /></button>;
  return (
    <SheetFrame title="Filtern" foot={<><Action label="Alles zeigen" glyph="IconUndo" onClick={() => set({ filter: {}, off: [], sheet: null })} /><Action label="Fertig" glyph="IconCheck" main onClick={close} /></>}>
      <h3 class="cap">Kategorie</h3>
      <div class="chips"><For each={[...state.categories.map((c) => c.name), "Ohne Kategorie"]}>{(n) => { const on = () => state.filter.category === n; return chip(n, on, () => put({ category: on() ? undefined : n, sub: undefined })); }}</For></div>
      <Show when={subs().length}><h3 class="cap">Unterkategorie</h3><div class="chips"><For each={subs()}>{(n) => { const on = () => state.filter.sub === n; return chip(n, on, () => put({ sub: on() ? undefined : n })); }}</For></div></Show>
      <section class="labelled years">
        <div class="monthstep">{turn(-1, "Voriges Jahr", "IconBack", () => y() <= history()[0].slice(0, 4))}<b aria-live="polite">{y()}</b>{turn(1, "Nächstes Jahr", "IconForward", () => y() >= thisMonth().slice(0, 4))}</div>
        <div class="monthpick"><For each={history().filter((m) => m.startsWith(y()))}>{(m) => <button type="button" aria-label={y() === thisMonth().slice(0, 4) ? `${monthName(m)} ${y()}` : monthName(m)} aria-pressed={state.filter.month === m} onClick={() => put({ month: state.filter.month === m ? undefined : m, range: undefined })}>{monthShort(m)}</button>}</For></div>
      </section>
    </SheetFrame>
  );
}

export function BulkSheet() {
  const { busy, run } = useBusy();
  const ids = () => state.picked.filter(bookingOf);
  const title = () => (ids().length === 1 ? "1 Buchung" : `${ids().length} Buchungen`);
  const put = (place: Place) => {
    if (busy()) return;
    const said = `${title()} ${ids().length === 1 ? "zählt" : "zählen"} jetzt zu ${place.sub ?? place.category}.`;
    void run(async () => {
      if (!(await tell({ do: "sortMany", ids: ids(), place }))) return;
      set({ picked: [], sheet: null });
      say(said);
    });
  };
  return (
    <SheetFrame steady title={`${title()} zuordnen`} foot={<Action label="Abbrechen" glyph="IconClose" onClick={close} />}>
      <CategoryPick income value={null} onPick={put} />
    </SheetFrame>
  );
}
