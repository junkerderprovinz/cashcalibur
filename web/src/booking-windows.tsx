import { For, Show, createMemo, createSignal, onCleanup, untrack, type Accessor, type JSX } from "solid-js";
import { Select } from "@glimstone/solid/Select";
import { dropAsk, dropSaid, sortedSaid } from "./booking-words.ts";
import { useBusy } from "./busy.ts";
import { history, thisMonth, today } from "./calendar.ts";
import { ArtGrid, CategoryPick, count } from "./categories.tsx";
import { type Art, type Booking, type Tint } from "./data.ts";
import { MonthPick, SymbolButton } from "./fields.tsx";
import { useEdit } from "./entry.tsx";
import { daysBetween, joined, longDay, money, monthName, shortDay, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { goalStep } from "./goals.tsx";
import { Amount, CrossingRow, Ties, useLink, useSplit } from "./parts.tsx";
import { guaranteeSaid, isRunning } from "./guarantee.ts";
import { named, plural, t } from "./i18n.ts";
import { SPANS, type Span } from "./periods.ts";
import { pictureOf } from "./pictures.ts";
import { PotRow, potStep } from "./pot.tsx";
import { projectStep } from "./projects.tsx";
import { useReceipt } from "./receipt.tsx";
import { isShort, outlook, paid } from "./shortfall.ts";
import { fedBy, standingOf } from "./standing.ts";
import { WHOLE, act, set, state, type Filter, type Place } from "./state.ts";
import { active, alikeOf, attempt, bookingOf, close, closeWithout, dayOf, free, ideaOf, noteOf, open, patchBooking, payday, sayDone, sortBooking, spanFilter, spanOf, suggested, tell, type Suggested } from "./store.ts";
import { byCategory, countsForTax } from "./tax.ts";
import { Action, CategoryTile, Drop, Facts, Picture, Row, SheetFrame, Shut, Switch, Tile, accountName, steps, type FrameParts } from "./ui.tsx";
import { RangeWheels } from "./wheels.tsx";

/** A day without its weekday. */
const plainDay = (iso: string) => longDay(iso).replace(/^\S+ /, "");

type Frame = (p: Accessor<FrameParts>) => JSX.Element;
/** With `shut` the buttons in the foot come with one that closes the window around it. */
export function BookingBody(props: { id: string; frame: Frame; shut?: boolean }) {
  closeWithout(() => state.sheet?.kind !== "booking" || bookingOf(props.id));
  return <Show when={bookingOf(props.id)}>{(b) => <BookingSteps b={b} frame={props.frame} shut={props.shut} />}</Show>;
}
type Step = "choose" | "picked" | "art" | "project" | "receipt" | "goal" | "split" | "link" | "edit" | "pot";
function BookingSteps(props: { b: Accessor<Booking>; frame: Frame; shut?: boolean }) {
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
    if (now === "edit") return edit.at();
    if (now && (now !== "goal" || steady())) return now;
    return b().fix ? "fix" : b().category || b().refundOf ? "main" : "open";
  });
  const project = () => state.projects.find((p) => p.id === b().project);
  const category = () => state.categories.find((c) => c.name === b().category);
  const kind = () => category()?.kind;
  const bought = () => bookingOf(b().refundOf ?? "");
  const art = () => pictureOf(b()) ?? category()?.subs.find((s) => s.name === b().sub)?.art ?? category()?.art ?? "z-fragezeichen";
  const fed = () => (steady() ? fedBy(steady()!.key).map((g) => g.name) : []);
  const alike = createMemo(() => alikeOf(b()));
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
  const ownFoot = (change: boolean) => (
    <Show when={b().own || !change}>
      <Drop ask={dropAsk(b())} disabled={busy()} onClick={drop} />
      <Show when={props.shut}><Shut /></Show>
      <Show when={change}><Action label={t("Edit")} glyph="IconPencil" class="at-edit" onClick={() => { edit.fill(); setStep("edit"); }} /></Show>
    </Show>
  );
  const drop = () => run(async () => {
    const said = dropSaid(b());
    if (await tell({ do: "deleteBooking", id: b().id })) sayDone(said);
  });
  const back = () => <Action label={t("Back")} glyph="IconBack" onClick={home} />;

  const choosing = (loose: boolean): FrameParts => ({ at: "choose", back: loose ? undefined : home, foot: loose ? ownFoot(true) : back(), body: (
    <div class="stack">
      <Show when={loose}><Amount b={b()} /></Show>
      <Show when={ideaOf(b())}>{(idea) => <Row name={t("Does this belong to {place}?", { place: named(idea().sub ?? idea().category) })} sub={idea().sub ? t("Suggested by your AI, {category}", { category: named(idea().category) }) : t("Suggested by your AI")} tile={<CategoryTile name={idea().category} sub={idea().sub} />} end={<Action label={t("Yes")} glyph="IconCheck" disabled={busy()} onClick={() => put(idea(), true)} />} />}</Show>
      <Show when={loose}><CrossingRow b={b()} /></Show>
      <CategoryPick income value={b().category ? { category: b().category!, sub: b().sub } : null} onNew={() => open({ kind: "category", assign: b().id })} onPick={pick} />
      <Show when={loose}>{ties()}</Show>
    </div>
  ) });
  const main = (): FrameParts => ({ foot: ownFoot(true), body: (
    <div class="stack">
      <Show when={!b().route}><SymbolButton art={art()} onClick={() => setStep("art")} /></Show>
      <Amount b={b()} />
      <Show when={b().amount > 0 && b().category && !kind()}><p class="note">{t("Money back. The amount comes off {category}.", { category: named(b().category!) })}</p></Show>
      <div class="rows">
        <Show when={b().refundOf} fallback={<Row class="at-place" name={named(b().sub ?? b().category ?? "")} sub={b().sub ? named(b().category!) : t("Category")} tile={<CategoryTile name={b().category} sub={b().sub} />} onClick={() => setStep("choose")} />}>
          <Row class="at-place" name={named(b().sub ?? b().category ?? "Ohne Kategorie")} sub={t("Same as the purchase")} tile={<CategoryTile name={b().category} sub={b().sub} />} onClick={bought() && (() => open({ kind: "booking", id: b().refundOf! }))} />
        </Show>
        <Show when={b().contract}>{(name) => <Row name={t("Go to the contract")} tile={<Tile art="y-vertrag" />} onClick={() => open({ kind: "contract", id: name() })} />}</Show>
        <CrossingRow b={b()} />
        <Show when={!kind() && !b().refundOf}><Switch label={t("Counts as spending")} art="b-kasse" checked={!b().aside} onChange={(on) => patchBooking(b().id, { aside: !on })} /></Show>
        <Show when={kind() !== "move" && !b().route && !b().refundOf}><Switch label={t("For your tax return")} art="b-paragraf" checked={countsForTax(b())} onChange={(on) => patchBooking(b().id, { tax: on === byCategory(b()) ? null : on })} /></Show>
      </div>
      {ties()}
      <Show when={b().amount < 0 && !b().route}>
        <div class="rows">
          <PotRow b={b()} onClick={() => setStep("pot")} />
          <Row class="at-project" name={project()?.name ?? t("Collection")} sub={project() ? t("Collection") : t("Such as a trip, a party or a renovation")} tile={<Tile art={project()?.art ?? "h-muenzalbum"} />} onClick={() => setStep("project")} />
          <Row class="at-receipt" name={t("Receipt")} sub={b().guarantee ? guaranteeSaid(b().guarantee!) : b().receipt ? t("Photo attached") : t("Attach a photo")} tile={<Tile art="beleg" />} onClick={() => setStep("receipt")} />
        </div>
      </Show>
      <Show when={steady()}><div class="rows"><Row class="at-goal" name={t("Savings goal")} sub={fed().length ? t("Counts towards {goals}", { goals: fed().join(t(" and ")) }) : t("Count towards a goal every month")} tile={<Tile art="z-zielscheibe" />} onClick={() => setStep("goal")} /></div></Show>
      <NoteField b={b()} />
      <Show when={alike().length > 1}><p class="from">{b().route ? t("{n} transfers since {month}", { n: alike().length, month: since() }) : t("{n} transactions with {name} since {month}", { n: alike().length, name: b().name, month: since() })}</p></Show>
    </div>
  ) });
  const parts = steps(at, (now): FrameParts => {
    switch (now) {
      case "project": return projectStep(b(), home);
      case "goal": return goalStep(steady()!, home);
      case "link": return link();
      case "pot": return potStep(b, home);
      case "edit": case "edit-category": case "edit-account": case "edit-day": return edit.parts();
      case "split": case "split-pick": return split.parts();
      case "receipt": case "receipt-new": case "receipt-guarantee": return receipt.parts();
      case "art": return { at: "art", back: home, body: <ArtGrid value={art()} onPick={paint} hint={t("For example Peru or cinema")} />, foot: <>{back()}<Show when={b().art}><Action label={t("Reset")} glyph="IconUndo" onClick={() => paint(null)} /></Show></> };
      case "picked": {
        const place = picked()!;
        return {
          at: "picked", back: () => setStep(b().category ? "choose" : null),
          body: (
            <div class="stack">
              <p class="said">{t("Should all transactions with {name} go into {place}?", { name: b().name, place: named(place.sub ?? place.category) })}</p>
              <div class="rows"><Row name={named(place.sub ?? place.category)} sub={place.sub ? named(place.category) : undefined} tile={<CategoryTile name={place.category} sub={place.sub} />} value={count(alike().length)} /></div>
            </div>
          ),
          foot: <><Action label={t("Only this one")} glyph="IconCheck" disabled={busy()} onClick={() => put(place, false)} /><Action label={t("All")} glyph="IconConfirm" main disabled={busy()} onClick={() => put(place, true)} /></>,
        };
      }
      case "fix": return { foot: ownFoot(false), body: (
        <div class="stack">
          <Amount b={b()} />
          <p class="note">{t("This brings the balance back in line with what was really there.")}</p>
          <Show when={b().amount < 0 && !kind()}><div class="rows"><Switch label={t("Counts as spending")} art="b-kasse" checked={false} onChange={() => patchBooking(b().id, { aside: false, fix: false })} /></div></Show>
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
      <label class="field"><Glyph name={ki() ? "IconKi" : "IconNote"} size={18} /><input aria-label={t("Note")} placeholder={t("Note, such as headphones")} autocomplete="off" value={typed() ?? note().text} onInput={(e) => type(e.currentTarget.value)} onBlur={save} /></label>
      <Show when={props.b.purpose}><p class="from">{ki() ? t("Taken from the reference by your AI: {reference}", { reference: props.b.purpose! }) : t("Reference: {reference}", { reference: props.b.purpose! })}</p></Show>
    </div>
  );
}
export function FreeSheet() {
  const f = createMemo(free);
  const rest = (): [string, JSX.Element][] => (isShort(f().left)
    ? [[t("Short by"), <strong>{money(-f().left)}</strong>]]
    : [[t("Left to spend"), <strong>{money(f().left)}</strong>], [plural(f().days, "Spread over 1 day", "Spread over {n} days"), t("{amount} a day", { amount: money(f().perDay) })]]);
  /** What else there is, by name while that stays short. */
  const others = () => { const names = active().filter((a) => a.name !== f().from).map((a) => named(a.name)); return names.length > 3 ? t("Your other accounts") : joined(names); };
  return (
    <SheetFrame title={t("How this amount adds up")}>
      <p class="said">{t(paid() ? "The contracts due before your salary on {day} come off your balance. What's left after that is yours to spend." : "The contracts still due by the end of the month on {day} come off your balance. What's left after that is yours to spend.", { day: shortDay(payday().day) })}</p>
      <Facts list={[[f().from ? t("Balance of {account}", { account: named(f().from!) }) : t("Account balance"), money(f().balance)], ...f().debits.map((b): [string, string] => [`${b.name}, ${dayOf(b)}`, signed(b.amount)]), ...f().reserves.map((c): [string, string] => [t("Set aside for {name}", { name: c.name }), signed(-c.saved!)]), ...rest()]} />
      <p class="note">{t("If you keep spending as you have so far in {month}, {outlook}.", { month: monthName(thisMonth()), outlook: outlook() })}{others() && ` ${t(active().length === 2 ? "{accounts} doesn't count here." : "{accounts} don't count here.", { accounts: others() })}`}</p>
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
        const day = () => longDay(b().day);
        return (
          <SheetFrame title={b().name}>
            <div class="stack">
              <div class="head"><p class="big glim-num">{signed(b().amount)}</p><p class="quiet">{n() <= 0 ? t("{day}, today", { day: day() }) : n() === 1 ? t("{day}, tomorrow", { day: day() }) : t("{day}, in {n} days", { day: day(), n: n() })}</p></div>
              <Facts list={[[t("Account"), named(accountName(b().account))], [t("Category"), named(b().sub ?? b().category ?? "Ohne Kategorie")]]} />
              <Show when={past().length}><h3 class="cap">{t("Most recently")}</h3><Facts list={past().map((x) => [plainDay(x.day), signed(x.amount)])} /></Show>
            </div>
          </SheetFrame>
        );
      }}
    </Show>
  );
}

export function FilterSheet() {
  /** The running month is also a choice of its own, so its value does not tell that one month is being picked. */
  const [single, setSingle] = createSignal(untrack(() => spanOf(state.filter)) === "one");
  const span = () => (single() ? "one" : spanOf(state.filter));
  const covered = createMemo(() => state.bookings.some(isRunning));
  const taxed = createMemo(() => state.bookings.some(countsForTax));
  const put = (patch: Filter) => set({ filter: { ...state.filter, ...patch } });
  const cut = (to: Span) => { setSingle(to === "one"); put(spanFilter(to)); };
  /** Planned bookings may lie beyond the running year. */
  const latest = () => {
    const newest = state.bookings[0]?.day ?? "";
    return `${(newest > today() ? newest : today()).slice(0, 4)}-12-31`;
  };
  const chip = (label: string, on: () => boolean, click: () => void) => <button type="button" class="chip" aria-pressed={on()} onClick={click}>{label}</button>;
  const spans = SPANS.map(([value, label]) => ({ value, label, glyph: () => <Glyph name="IconCalendar" size={16} /> }));
  const all = (label: string) => ({ value: "", label, glyph: () => <Glyph name="IconViewList" size={16} /> });
  const pictured = (value: string, art: Art | null, tint: Tint) => ({ value, label: named(value), glyph: () => <span class="optionart"><Picture art={art} letter={named(value)} tint={tint} /></span> });
  const categories = createMemo(() => [all(t("All")), ...state.categories.map((c) => pictured(c.name, c.art, c.hue)), pictured("Ohne Kategorie", "z-fragezeichen", 0)]);
  const parts = createMemo(() => {
    const c = state.categories.find((x) => x.name === state.filter.category);
    return c?.subs.length ? [all(t("All")), ...c.subs.map((s) => pictured(s.name, s.art ?? c.art, c.hue)), pictured(WHOLE, c.art, c.hue)] : [];
  });
  return (
    <SheetFrame title={t("Filter")} foot={<><Action label={t("Show everything")} glyph="IconUndo" onClick={() => set({ filter: {}, off: [], sheet: null })} /><Action label={t("Done")} glyph="IconCheck" main onClick={close} /></>}>
      <h3 class="cap">{t("Period")}</h3>
      <Select label={t("Period")} hideLabel width="fill" options={spans} value={span()} onChange={cut} />
      <Show when={single() && state.filter.month}>{(month) => <MonthPick value={month()} first={history()[0]} onPick={(m) => put({ month: m, range: undefined })} />}</Show>
      <Show when={span() === "own" && state.filter.range}>{(r) => <RangeWheels from={r().from} to={r().to} last={latest()} onPick={(from, to) => put({ month: undefined, range: { kind: "own", from, to } })} />}</Show>
      <h3 class="cap">{t("Category")}</h3>
      <Select label={t("Category")} hideLabel width="fill" options={categories()} value={state.filter.category ?? ""} onChange={(name) => put({ category: name || undefined, sub: undefined })} />
      <Show when={parts().length}>
        <h3 class="cap">{t("Subcategory")}</h3>
        <Select label={t("Subcategory")} hideLabel width="fill" options={parts()} value={state.filter.sub ?? ""} onChange={(name) => put({ sub: name || undefined })} />
      </Show>
      <Show when={covered() || taxed()}>
        <h3 class="cap">{t("Show only")}</h3>
        <div class="chips">
          <Show when={covered()}>{chip(t("With a warranty"), () => !!state.filter.guarantee, () => put({ guarantee: !state.filter.guarantee }))}</Show>
          <Show when={taxed()}>{chip(t("For your tax return"), () => !!state.filter.tax, () => put({ tax: !state.filter.tax }))}</Show>
        </div>
      </Show>
    </SheetFrame>
  );
}

/** Everything the assistant would sort. Nothing moves before the yes. */
export function SuggestedSheet() {
  const { busy, run } = useBusy();
  const [off, setOff] = createSignal<string[]>([]);
  const all = createMemo(suggested);
  const keyOf = (s: Suggested) => JSON.stringify([s.name, s.place]);
  const ids = createMemo(() => all().filter((s) => !off().includes(keyOf(s))).flatMap((s) => s.ids));
  const take = () => run(async () => {
    const sorted = await attempt(act<number>({ do: "takeIdeas", ids: ids() }));
    if (sorted === undefined) return;
    close();
    sayDone(plural(sorted, "1 transaction now has a category.", "{n} transactions now have a category."));
  });
  return (
    <SheetFrame steady title={t("Suggestions from your AI")} foot={<><Action label={t("Not now")} glyph="IconClose" onClick={close} /><Action label={plural(ids().length, "Use {n}", "Use {n}")} glyph="IconCheck" main disabled={!ids().length || busy()} onClick={() => void take()} /></>}>
      <div class="stack">
        <p class="said">{t("Switch off what doesn't fit. Later transactions of the same name are then categorised without being asked.")}</p>
        <div class="rows">
          <For each={all()}>
            {(s) => <Switch label={s.name} sub={`${named(s.place.sub ?? s.place.category)}, ${count(s.ids.length)}`} tile={<CategoryTile name={s.place.category} sub={s.place.sub} />} checked={!off().includes(keyOf(s))} onChange={(on) => setOff(on ? off().filter((k) => k !== keyOf(s)) : [...off(), keyOf(s)])} />}
          </For>
        </div>
      </div>
    </SheetFrame>
  );
}

export function BulkSheet() {
  const { busy, run } = useBusy();
  const ids = () => state.picked.filter(bookingOf);
  const put = (place: Place) => {
    if (busy()) return;
    const all = ids();
    void run(async () => {
      const sorted = await attempt(act<number>({ do: "sortMany", ids: all, place }));
      if (sorted === undefined) return;
      set({ picked: [], sheet: null });
      sayDone(sortedSaid(sorted, all.length, place));
    });
  };
  return (
    <SheetFrame steady title={plural(ids().length, "Categorise 1 transaction", "Categorise {n} transactions")} foot={<Action label={t("Cancel")} glyph="IconClose" onClick={close} />}>
      <CategoryPick income value={null} onPick={put} />
    </SheetFrame>
  );
}
