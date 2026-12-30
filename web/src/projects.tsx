import { For, Show, createSignal, untrack } from "solid-js";
import { Card } from "@glimstone/solid";
import { useBusy } from "./busy.ts";
import { today } from "./calendar.ts";
import { ArtGrid, count, guess } from "./categories.tsx";
import { total, type Booking, type Project } from "./data.ts";
import { Field, SymbolButton, amountOnly } from "./fields.tsx";
import { asTyped, currencySign, daysBetween, euros, exact, money, relativeDay, shortDay, signed, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { named, plural, t } from "./i18n.ts";
import { onlyChanges } from "./merge.ts";
import { longAgo, nextDayOf, spell } from "./periods.ts";
import { act, state } from "./state.ts";
import { attempt, bookingOf, close, closeWithout, nameOfBooking, noteOf, open, patchBooking, say, sayDone, spending, tell } from "./store.ts";
import { Portrait, ThingRow } from "./things.tsx";
import { Action, Bar, BookingRow, BookingTile, CategoryTile, Drop, Hero, Limited, Picture, Row, SheetFrame, Switch, Tile, go, nav, saveFoot, steps, type FrameParts } from "./ui.tsx";
import { RangeWheels } from "./wheels.tsx";
import { Words, allWords } from "./words.tsx";

const bookingsOf = (id: string) => state.bookings.filter((b) => b.project === id);
const spentOf = (list: Booking[]) => -total(spending(list)) || 0;
export const costOf = (id: string) => spentOf(bookingsOf(id));
export const isOn = (p: Project) => p.from <= today() && p.to >= today();
const byStart = () => state.projects.toSorted((a, b) => b.from.localeCompare(a.from));
const pageOf = (id: string) => `projekte/${encodeURIComponent(id)}`;
/** Whether the words of a collection take a booking in, which the server then does. */
const gathers = (p: Required<Pick<Project, "from" | "to" | "words" | "early">>, b: Booking) =>
  b.amount < 0 && !b.aside && !b.contract && !b.route && !b.fix && b.day <= p.to && (p.early || b.day >= p.from) &&
  p.words.some((w) => `${b.name} ${b.category ?? ""} ${b.sub ?? ""} ${noteOf(b).text} ${b.purpose ?? ""}`.toLowerCase().includes(w.toLowerCase()));

export function ProjectRow(props: { p: Project }) {
  const cost = () => costOf(props.p.id);
  const budget = () => props.p.budget;
  return <ThingRow art={props.p.art} name={props.p.name} sub={isOn(props.p) ? t("runs until {day}", { day: shortDay(props.p.to) }) : spell(props.p.from, props.p.to)} value={euros(cost())} under={budget() ? t("of {sum}", { sum: exact(budget()!) }) : undefined} share={budget() ? cost() / budget()! : undefined} over={!!budget() && cost() > budget()!} onClick={() => go(pageOf(props.p.id))} />;
}
export function Projects() {
  return (
    <Show when={state.projects.length} fallback={<div class="blank glim-hue"><Portrait art="reisen" /><h2>{t("What did it all cost in the end?")}</h2><p class="said">{t("Collect the transactions of a trip, a party or a renovation in one place. They keep their category.")}</p><Action label={t("Create a collection")} glyph="IconAdd" main onClick={() => open({ kind: "project" })} /></div>}>
      <div class="stack gap">
        <Card title={t("So far")} hint={t("Here you can see what something cost in total, across all categories.")} hueIndex={2}>
          <div class="rows"><For each={byStart()}>{(p) => <ProjectRow p={p} />}</For></div>
        </Card>
      </div>
    </Show>
  );
}

export function ProjectPage(props: { id: string }) {
  const project = () => state.projects.find((x) => x.id === props.id);
  return <Show when={project()} fallback={<p class="nothing">{t("This collection doesn't exist.")}</p>}>{(p) => <Collected p={p()} />}</Show>;
}
function Collected(props: { p: Project }) {
  const list = () => bookingsOf(props.p.id);
  const cost = () => spentOf(list());
  const budget = () => props.p.budget;
  const days = () => daysBetween(props.p.from, props.p.to < today() ? props.p.to : today()) + 1;
  const parts = () => state.categories.map((c) => ({ c, sum: spentOf(list().filter((b) => b.category === c.name)) })).filter((x) => x.sum > 0).sort((a, b) => b.sum - a.sum);
  const line = () => {
    if (budget()) return cost() > budget()! ? t("{sum} more than planned", { sum: euros(cost() - budget()!) }) : t("{sum} left of {budget}", { sum: euros(budget()! - cost()), budget: exact(budget()!) });
    return list().length && days() > 0 ? t("{sum} a day", { sum: euros(cost() / days()) }) : t("No transactions in it yet");
  };
  return (
    <div class="grid two">
      <div class="stack">
        <Portrait art={props.p.art} name={props.p.name} />
        <Hero label={spell(props.p.from, props.p.to)} value={cost()} format={money}>
          <span class="hero-line">{line()}</span>
          <Show when={budget()}>{(b) => <Bar share={cost() / b()} over={cost() > b()} />}</Show>
        </Hero>
        <div class="pair">
          <Action label={t("Collect transactions")} glyph="IconAdd" main wide onClick={() => open({ kind: "collect", id: props.p.id })} />
          <Show when={!props.p.theirs}><Action label={t("Edit")} glyph="IconPencil" wide onClick={() => open({ kind: "project", id: props.p.id })} /></Show>
        </div>
        <Show when={props.p.theirs}><p class="from">{t("Only whoever created this collection can change it.")}</p></Show>
      </div>
      <div class="stack gap">
        <Show when={parts().length > 1}><Card title={t("Expenses")} hueIndex={1}><div class="rows"><For each={parts()}>{({ c, sum }) => <Row name={named(c.name)} tile={<CategoryTile name={c.name} />} value={euros(sum)} below={<Bar share={sum / parts()[0].sum} tint={c.hue} />} />}</For></div></Card></Show>
        <Card title={t("Transactions")} hueIndex={0}>
          <Limited items={list()} first={8} all={t("Show all")} render={(b) => <BookingRow b={b} day={relativeDay(b.day, today())} />} />
          <Show when={!list().length}><p class="nothing">{t("Nothing collected yet.")}</p></Show>
        </Card>
      </div>
    </div>
  );
}

export function ProjectWindow(props: { id?: string }) {
  const id = untrack(() => props.id);
  const project = () => state.projects.find((p) => p.id === id);
  const old = untrack(project);
  if (id) closeWithout(project);
  const { busy, run } = useBusy();
  const [step, setStep] = createSignal<"form" | "art" | "days">("form");
  const [name, setName] = createSignal(old?.name ?? "");
  const [art, setArt] = createSignal(old?.art);
  const [from, setFrom] = createSignal(old?.from ?? today());
  const [to, setTo] = createSignal(old?.to ?? nextDayOf(today(), 7));
  const [budget, setBudget] = createSignal(old?.budget ? asTyped(old.budget) : "");
  const [words, setWords] = createSignal(old?.words ?? []);
  const [text, setText] = createSignal("");
  const [early, setEarly] = createSignal(old?.early ?? false);
  const form = () => setStep("form");
  const shown = () => art() ?? guess(name()) ?? "reisen";
  const all = () => allWords(words(), text());
  const said = () => {
    if (!all().length) return t("If a keyword appears in the name, note or category, the transaction is added by itself.");
    const rule = { from: from(), to: to(), words: all(), early: early() };
    const hits = state.bookings.filter((b) => gathers(rule, b)).length;
    return hits ? t("Fits {transactions}, new ones are added by themselves.", { transactions: count(hits) }) : t("No transaction fits so far, new ones are added by themselves.");
  };
  const typed = () => ({ name: name().trim(), art: shown(), from: from(), to: to(), budget: toNumber(budget()) || null, words: all(), early: early() });
  const opened = untrack(typed);
  const save = () => run(async () => {
    const now = project();
    const next = now ? onlyChanges(opened, typed(), { ...now, budget: now.budget ?? null, words: now.words ?? [], early: now.early ?? false }) : typed();
    const saved = await attempt(act<{ id: string; added: number }>({ do: "putProject", project: { ...next, id: id ?? null } }));
    if (!saved) return;
    const values = { name: next.name };
    if (!saved.added) say(t(id ? "{name} is saved." : "{name} is set up.", values));
    else if (id) say(plural(saved.added, "{name} is saved, and 1 transaction was added.", "{name} is saved, and {n} transactions were added.", values));
    else say(plural(saved.added, "{name} is set up, and 1 transaction was added.", "{name} is set up, and {n} transactions were added.", values));
    close();
    if (id) return;
    go(pageOf(saved.id));
    if (next.from <= today()) setTimeout(() => open({ kind: "collect", id: saved.id }), 60);
  });
  const drop = () => run(async () => {
    const gone = project()!.name;
    const onPage = location.hash.startsWith("#/projekte/");
    if (!(await tell({ do: "deleteProject", id }))) return;
    close();
    if (onPage) { nav.replaced = true; location.replace("#/projekte"); }
    sayDone(t("{name} is deleted. The transactions stay.", { name: gone }));
  });
  const formBody = () => (
    <div class="stack">
      <SymbolButton art={shown()} onClick={() => setStep("art")} />
      <Field label={t("Name")} hint={t("Name, such as Italy in May")} value={name()} onChange={setName} />
      <div class="rows"><Row name={t("Period")} sub={spell(from(), to())} tile={<Tile art="z-kalender" />} onClick={() => setStep("days")} /></div>
      <Field label={t("{sign} budget", { sign: currencySign() })} hint={t("Budget in {sign}, if you have one", { sign: currencySign() })} value={budget()} onChange={setBudget} clean={amountOnly} number />
      <div class="labelled"><span class="cap">{t("Rule")}</span>
        <Words words={words()} text={text()} onWords={setWords} onText={setText} hint={t("Keyword, such as {word}", { word: name().trim() || "Peru" })}><p class="from">{said()}</p></Words>
        <Show when={all().length}><div class="rows"><Switch label={t("Before the period too, such as deposits")} art="z-kalender" checked={early()} onChange={setEarly} /></div></Show>
      </div>
    </div>
  );
  const parts = steps(step, (at): FrameParts => {
    switch (at) {
      case "art": return { title: t("Choose a picture"), back: form, body: <ArtGrid value={shown()} onPick={(a) => { setArt(a); form(); }} hint={t("For example Italy or moving house")} /> };
      case "days": return { title: t("From when to when?"), back: form, foot: <Action label={t("Done")} glyph="IconCheck" main onClick={form} />, body: <RangeWheels first={longAgo()} from={from()} to={to()} last={`${Number(today().slice(0, 4)) + 2}-12-31`} onPick={(a, b) => { setFrom(a); setTo(b); }} /> };
      case "form": return { title: id ? t("Edit collection") : t("New collection"), body: formBody(), foot: <><Show when={id}><Drop ask={t("Really delete?")} disabled={busy()} onClick={drop} /></Show>{saveFoot(id ? t("Save") : t("Create"), save, () => !name().trim() || Number.isNaN(toNumber(budget())) || busy(), id ? "IconSave" : "IconCheck")}</> };
    }
  });
  return <SheetFrame steady title={parts().title!} at={step()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}

export function CollectWindow(props: { id: string }) {
  const id = untrack(() => props.id);
  const project = () => state.projects.find((x) => x.id === id);
  closeWithout(project);
  return <Show when={project()}>{(p) => <Collect p={p()} />}</Show>;
}
/** Puts bookings into a collection. Those from its days come first, a search finds the rest. */
function Collect(props: { p: Project }) {
  const id = untrack(() => props.p.id);
  const [find, setFind] = createSignal("");
  const q = () => find().trim().toLowerCase();
  const near = (b: Booking) => b.day >= nextDayOf(props.p.from, -3) && b.day <= nextDayOf(props.p.to, 3);
  const fits = (b: Booking) => (q() ? `${nameOfBooking(b)} ${named(b.sub ?? "")} ${named(b.category ?? "")} ${noteOf(b).text}`.toLowerCase().includes(q()) : b.project === id || (near(b) && b.amount < 0 && !b.aside && !b.contract && !b.project));
  // By their ids, so that a row stays where it is while its switch is turned.
  const list = () => state.bookings.filter(fits).map((b) => b.id);
  const inside = () => bookingsOf(id).length;
  return (
    <SheetFrame steady title={props.p.name} foot={<Action label={t("Done")} glyph="IconCheck" main onClick={close} />}>
      <div class="stack">
        <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={t("Search transactions")} placeholder={t("Name, note or category")} value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
        <p class="from" role="status">{q() ? plural(inside(), "From all transactions. 1 is in the collection, for {sum}.", "From all transactions. {n} are in the collection, for {sum}.", { sum: money(costOf(id)) }) : plural(inside(), "From these days. 1 transaction is in the collection, for {sum}.", "From these days. {n} transactions are in the collection, for {sum}.", { sum: money(costOf(id)) })}</p>
        <Show when={`?${q()}`} keyed>{(_) => <Limited items={list()} first={12} all={t("Show all")} render={(b) => <CollectRow id={b} into={id} />} />}</Show>
        <Show when={!list().length}><p class="nothing">{q() ? t("Nothing found for “{search}”.", { search: find().trim() }) : t("There were no transactions on these days.")}</p></Show>
      </div>
    </SheetFrame>
  );
}
function CollectRow(props: { id: string; into: string }) {
  return (
    <Show when={bookingOf(props.id)}>
      {(b) => {
        const on = () => b().project === props.into;
        const other = () => (on() ? undefined : state.projects.find((x) => x.id === b().project)?.name);
        return (
          <button type="button" role="switch" aria-checked={on()} class="row" onClick={() => patchBooking(props.id, { project: on() ? "" : props.into })}>
            <BookingTile b={b()} />
            <span class="tx"><span class="nm">{nameOfBooking(b())}</span><span class="sb">{shortDay(b().day)}{other() ? `, ${t("in {collection} so far", { collection: other()! })}` : ""}</span></span>
            <span class="val glim-num">{signed(b().amount)}</span>
            <span class="sw" aria-hidden="true"><i /></span>
          </button>
        );
      }}
    </Show>
  );
}

/** The step in a booking's window that says which collection it belongs to. */
export function projectStep(b: Booking, done: () => void): FrameParts {
  const { busy, run } = useBusy();
  const put = (project: string) => { if (!busy()) void run(async () => { if (await patchBooking(b.id, { project })) done(); }); };
  return {
    at: "project", back: done, foot: <Action label={t("Back")} glyph="IconBack" onClick={done} />,
    body: (
      <div class="stack">
        <p class="said">{t("What does {name} belong to? The category stays as it is.", { name: nameOfBooking(b) })}</p>
        <div class="rows">
          <For each={byStart()}>{(p) => <Row class="thing" name={p.name} sub={spell(p.from, p.to)} tile={<span class="tile art" aria-hidden="true"><Picture art={p.art} /></span>} plain picked={p.id === b.project} onClick={() => put(p.id)} />}</For>
          <Show when={b.project}><Row name={t("Belongs to none of these")} tile={<Tile art="z-kiste" />} plain onClick={() => put("")} /></Show>
        </div>
        <Action label={t("New collection")} glyph="IconAdd" wide onClick={() => open({ kind: "project" })} />
      </div>
    ),
  };
}
