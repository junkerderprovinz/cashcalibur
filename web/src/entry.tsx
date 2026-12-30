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
import { named, t } from "./i18n.ts";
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
  <Row name={props.name} tile={<Tile glyph={props.glyph} />} value={<Show when={props.value} fallback={<span class="missing">{t("Choose")}</span>}>{props.value}</Show>} under={props.under} onClick={() => props.onClick()} />
);

const back = (home: () => void) => <Action label={t("Back")} glyph="IconBack" onClick={home} />;
function categoryStep(value: Place | null, home: () => void, onPick: (p: Place) => void, which: { income?: boolean; only?: string } = {}): FrameParts {
  return { title: t("Which category?"), back: home, foot: back(home), body: <CategoryPick {...which} value={value} onPick={(p) => { onPick(p); home(); }} /> };
}
/** Only accounts without a connection can be chosen, the others get their bookings from the bank. */
function accountStep(value: string | null, home: () => void, onPick: (id: string) => void): FrameParts {
  const others = () => state.banks.map((b) => b.name).filter((name) => accountsAt(name).some((a) => !a.coins));
  return { title: t("Which account?"), back: home, foot: back(home), body: (
    <div class="stack">
      <Show when={byHand().length} fallback={<><p class="said">{t("Transactions you add by hand go to an account of your own, such as cash. You can create one under accounts.")}</p><Action label={t("Go to accounts")} glyph="IconWallet" wide onClick={() => { close(); go("vermoegen"); }} /></>}>
        <div class="rows"><For each={byHand()}>{(a) => <Row name={named(a.name)} sub={heldBy(a)} tile={<AccountTile a={a} />} value={money(worthOf(a))} plain picked={a.id === value} onClick={() => { onPick(a.id); home(); }} />}</For></div>
      </Show>
      <Show when={others().length}><p class="from">{t(others().length === 1 ? "{banks} sends its transactions by itself." : "{banks} send their transactions by themselves.", { banks: joined(others()) })}</p></Show>
    </div>
  ) };
}
function dayStep(value: Accessor<string>, home: () => void, onPick: (day: string) => void): FrameParts {
  const last = untrack(() => (value() > today() ? value() : today()));
  return { title: t("On which day?"), back: home, body: <DateWheels name={t("Day")} value={value()} first={longAgo()} last={last} onPick={onPick} />, foot: (
    <>
      <Show when={value() !== today()}><Action label={t("Today")} glyph="IconCalendar" onClick={() => onPick(today())} /></Show>
      <Action label={t("Done")} glyph="IconCheck" main onClick={home} />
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
    sayDone(t("{name} has been changed.", { name: name().trim() }));
  });
  const form = (): FrameParts => ({ back: done, body: (
    <div class="stack">
      <Show when={b().split} fallback={<AmountInput label={t("Amount")} value={amount()} onChange={setAmount} />}>
        <Amount b={b()} />
        <p class="note">{t("You can change the amount once the parts are joined again.")}</p>
      </Show>
      <div class="rows entry">
        <WriteRow label={b().amount < 0 ? t("What for") : t("Where from")} glyph="IconNote" hint={t("Name")} value={name()} onChange={setName} />
        <Show when={!b().refundOf && !b().route}><PickRow name={t("Category")} glyph="IconPie" value={categoryWord(place(), true)} onClick={() => setAt("edit-category")} /></Show>
        <PickRow name={t("Account")} glyph="IconWallet" value={named(accountName(account()))} onClick={() => setAt("edit-account")} />
        <PickRow name={t("Day")} glyph="IconCalendar" value={dayWord(day())} onClick={() => setAt("edit-day")} />
      </div>
    </div>
  ), foot: (
    <>
      <Action label={t("Cancel")} glyph="IconClose" onClick={done} />
      <Action label={t("Save")} glyph="IconSave" main disabled={busy() || !(toNumber(amount()) > 0) || !name().trim()} onClick={save} />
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
    if (!e) return say(told(said).text || t("I didn't understand that."));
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
    const title = name().trim() || (out() ? named(category) : t("Income"));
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
    if (whole) say(t("{name} for {sum} has been added to {account}.", { name: title, account: named(accountName(id)), sum }));
  });
  const rhythms = (): [Rhythm, string][] => [...(props.monthly ? [] : [[0, t("Once")] as [Rhythm, string]]), ...RHYTHMS.map(([n, label]): [Rhythm, string] => [n, label])];
  const receipt = () => (reading.busy() ? t("Reading it") : paper() ? t("Attached") : t("Take a photo|when adding a transaction"));
  const foot = (): JSX.Element => (
    <Show when={voice.heard() === null} fallback={<Hearing heard={voice.heard()!} onStop={voice.stop} />}>
      <Show when={!thinking.busy()} fallback={<Typing />}>
        <Action label={t("Cancel")} glyph="IconClose" onClick={close} />
        <Show when={hears && !props.monthly && out() && state.ki.on && state.ki.entry}><Action label={t("Dictate")} glyph="IconMic" class="at-voice" onClick={voice.start} /></Show>
        <Action label={t("Add|a transaction")} glyph="IconSave" main disabled={!(value() > 0) || (out() && !place()) || !account() || reading.busy() || saving.busy()} onClick={save} />
      </Show>
    </Show>
  );
  const form = (): FrameParts => ({ foot: foot(), body: (
    <div class="stack">
      <Show when={dictated()}><p class="note ok" role="status">{t("Taken from what you said. Have a quick look before you add it.")}</p></Show>
      <AmountInput label={t("Amount")} value={amount()} onChange={setAmount} />
      <Show when={!props.monthly}><Seg label={t("Type")} items={[["out", t("Expense")], ["in", t("Income")]]} value={kind()} onChange={(k) => { setKind(k); setPlace(null); setAuto(false); }} /></Show>
      <div class="rows entry">
        <WriteRow label={out() ? t("What for") : t("Where from")} glyph="IconNote" hint={out() ? t("Such as a bakery") : t("Such as a flea market")} value={name()} onChange={rename} />
        <PickRow name={t("Category")} glyph="IconPie" value={categoryWord(place(), out())} under={auto() ? t("from your rules") : undefined} onClick={() => setStep("category")} />
        <PickRow name={t("Account")} glyph="IconWallet" value={account() ? named(accountName(account()!)) : undefined} onClick={() => setStep("account")} />
        <PickRow name={t("Day")} glyph="IconCalendar" value={dayWord(day())} onClick={() => setStep("day")} />
        <Show when={out()}><PickRow name={t("How often")} glyph="IconSync" value={each() ? rhythmFor(each())[1] : t("Once")} onClick={() => setStep("often")} /></Show>
        <Show when={!props.monthly && out() && state.ki.on && state.ki.receipts}>
          <Row class="at-receipt" name={t("Receipt")} tile={<Tile glyph="IconReceipt" />} value={<span role="status">{receipt()}</span>} under={paper() === "read" && !reading.busy() ? t("and read") : undefined} onClick={() => { if (!reading.busy()) void pickReceipt("camera", shoot); }} />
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
      case "often": return { title: t("How often?"), back: home, foot: back(home), body: (
        <div class="stack">
          <div class="rows"><For each={rhythms()}>{([n, label]) => <Row name={label} plain picked={n === each()} onClick={() => { setEach(n); home(); }} />}</For></div>
          <div class="labelled"><span class="cap">{t("Your own interval")}</span>
            <div class="ownpick"><NumberField aria-label={t("Your own interval in months")} min={1} max={60} inputMode="numeric" unit={t("months")} value={each() || ""} onChange={(e) => { const n = Math.min(60, Math.floor(Number(e.currentTarget.value))); if (n > 0) setEach(n); }} /></div>
          </div>
        </div>
      ) };
      default: return form();
    }
  });
  return <SheetFrame steady title={parts().title ?? (props.monthly ? t("Add a contract") : t("Add a transaction"))} at={at()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
