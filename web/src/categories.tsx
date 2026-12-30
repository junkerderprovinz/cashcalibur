import { For, Show, createSignal, onCleanup, onMount, untrack } from "solid-js";
import { createStore } from "solid-js/store";
import { RAINBOW, moveItem, reorderList } from "@glimstone/core";
import { Card, ColorPicker, EmptyState } from "@glimstone/solid";
import { Select } from "@glimstone/solid/Select";
import { OPTIONAL } from "./catalog.ts";
import { PICTURES, fromEntry, type Art, type Category, type Tint } from "./data.ts";
import { AmountInput, Field, amountOnly } from "./fields.tsx";
import { asTyped, count, currencySign, euros, exact, joined, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { SPARE, guess, plain } from "./guess.ts";
import { COMPONENTS, named, plural, t } from "./i18n.ts";
import { onlyChanges } from "./merge.ts";
import { pictureName } from "./pictures.ts";
import { act, state, type Hit, type Place } from "./state.ts";
import { attempt, bookingOf, close, closeWithout, held, open, say, sayDone, sortBooking, tell, useSent, usual } from "./store.ts";
import { kept, means } from "./stored-names.ts";
import { Action, CategoryTile, Drop, Picture, Row, SheetFrame, Switch, Tile, Typing, nav, saveFoot, steps, type FrameParts } from "./ui.tsx";
import { ask } from "./wire.ts";

export { count, guess };

/** The categories as pictures. One with subcategories asks for the finer choice next, which can be skipped. */
export function CategoryPick(props: { value: Partial<Place> | null; onPick: (p: Place) => void; income?: boolean; only?: string; onNew?: () => void }) {
  const [at, setAt] = createSignal<string | null>(null);
  const chosen = () => state.categories.find((c) => c.name === (props.only ?? at()));
  const pick = (c: Category) => {
    if (c.subs.length) setAt(c.name);
    else props.onPick({ category: c.name });
  };
  const all = () => (
    <div class="picks">
      <For each={state.categories.filter((c) => props.income || !c.kind || c.kind === "save")}>{(c) => <button type="button" aria-pressed={c.name === props.value?.category} onClick={() => pick(c)}><CategoryTile name={c.name} big /><span>{named(c.name)}</span></button>}</For>
      <Show when={props.onNew}><button type="button" onClick={() => props.onNew!()}><span class="tile art big plus" aria-hidden="true"><Glyph name="IconAdd" size={24} /></span><span>{t("New category")}</span></button></Show>
    </div>
  );
  return (
    <Show when={chosen()} fallback={all()}>
      {(c) => {
        const on = (sub: string) => props.value?.category === c().name && props.value.sub === sub;
        return (
          <div class="stack">
            <Show when={!props.only}><Row name={named(c().name)} sub={t("Back to all categories")} back tile={<CategoryTile name={c().name} />} onClick={() => setAt(null)} /></Show>
            <div class="picks">
              <button type="button" onClick={() => props.onPick({ category: c().name })}><CategoryTile name={c().name} big /><span>{t("Only {name}", { name: named(c().name) })}</span></button>
              <For each={c().subs}>{(s) => <button type="button" aria-pressed={on(s.name)} onClick={() => props.onPick({ category: c().name, sub: s.name })}><CategoryTile name={c().name} sub={s.name} big /><span>{named(s.name)}</span></button>}</For>
            </div>
          </div>
        );
      }}
    </Show>
  );
}

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
/** `was` is the name of a subcategory that is there already. Without a picture of its own it gets one that fits its name. */
interface Part { key: number; was?: string; name: string; art: Art | null | undefined; tax?: boolean }
type Step = "form" | "tax" | "art" | "away" | "into" | "sorting";

export function CategoryWindow(props: { id?: string; assign?: string }) {
  const old = untrack(() => state.categories.find((c) => c.name === props.id));
  const { sent, send } = useSent();
  const there = held(() => state.categories, old?.name);
  const now = () => (old ? there() : state.categories.find((c) => c.name === sent()));
  const [name, setName] = createSignal(old ? named(old.name) : "");
  const [art, setArt] = createSignal<Art | null | undefined>(old?.art);
  const [tint, setTint] = createSignal<Tint>(old?.hue ?? untrack(() => state.categories.length % 8));
  const [limit, setLimit] = createSignal(old?.limit ? asTyped(old.limit) : "");
  const [words, setWords] = createSignal(old?.words ?? "");
  const [subs, setSubs] = createStore<Part[]>((old?.subs ?? []).map((s, key) => ({ key, was: s.name, name: named(s.name), art: s.art, tax: s.tax })));
  const [tax, setTax] = createSignal(!!old?.tax);
  const [step, setStep] = createSignal<Step>("form");
  const [target, setTarget] = createSignal<number | null>(null);
  const [busy, setBusy] = createSignal(false);
  let here = true;
  onCleanup(() => { here = false; });
  closeWithout(() => !old || busy() || now());

  const fixed = old?.kind === "in" || old?.kind === "move";
  const shown = () => { const own = art(); return own === undefined ? guess(name()) : own; };
  const pictureOf = (s: Part) => (s.art === undefined ? guess(s.name) : s.art);
  const clean = () => name().trim();
  // While it is being saved, the category itself already carries the name.
  const taken = () => !busy() && !!clean() && [...state.categories.filter((c) => c !== now()).map((c) => c.name), "Ohne Kategorie"].some((n) => means(clean(), n));
  const list = () => subs.map((s) => ({ ...s, name: s.name.trim() })).filter((s) => s.name);
  const twice = () => list().some((s, i, all) => all.findIndex((x) => same(x.name, s.name) || means(s.name, kept(x.name, x.was))) !== i);
  const mine = () => (old ? state.bookings.filter((b) => b.category === now()?.name) : []);
  const uses = (sub?: string) => (sub ? mine().filter((b) => b.sub === sub).length : 0);
  const sorts = () => state.ki.on && state.ki.sort;
  const saved = (name: string) => { close(); say(t(old ? "{name} has been saved." : "{name} has been created.", { name: named(name) })); };
  const typed = () => ({ name: kept(clean(), old?.name), limit: toNumber(limit()) || null, tax: tax(), art: shown(), hue: tint(), subs: list().map((s) => ({ name: kept(s.name, s.was), art: pictureOf(s), tax: !!s.tax, was: s.was })), words: words().trim() });
  const opened = untrack(typed);
  /** Without one of its parts the whole becomes the others. */
  const gather = (key: number, on: boolean) => {
    if (tax()) setSubs({}, "tax", true);
    setTax(false);
    setSubs((s) => s.key === key, "tax", on);
  };
  const forTax = () => { const parts = list().filter((s) => s.tax).map((s) => s.name); return tax() ? t("Everything") : parts.length ? t("Only {name}", { name: joined(parts) }) : t("None of it"); };

  const save = async () => {
    const was = now();
    const category = old ? onlyChanges(opened, typed(), { ...was!, tax: !!was!.tax, subs: was!.subs.map((s) => ({ ...s, tax: !!s.tax, was: s.name })) }) : typed();
    const { name: to, words: about, subs: parts } = category;
    const dropped = opened.subs.filter((s) => !list().some((x) => x.was === s.name)).map((s) => s.name);
    setBusy(true);
    const done = await send(to, act({ do: "putCategory", was: was?.name ?? null, category, dropped }).then(() => true));
    if (!done) return void setBusy(false);
    if (props.assign && bookingOf(props.assign)) {
      const id = props.assign;
      await sortBooking(id, { category: to }, true);
      return open({ kind: "booking", id });
    }
    if (!sorts() || fixed) return saved(to);
    setStep("sorting");
    const found = await ask<{ hits: Hit[] }>("POST", "ki/fitting", { name: to, words: about, subs: parts.map((s) => s.name) }).catch(() => ({ hits: [] }));
    if (!here) return;
    if (found.hits.length) open({ kind: "sort-in", id: to, hits: found.hits });
    else saved(to);
  };
  const drop = async (to: Place | "auto" | null) => {
    if (busy()) return;
    const from = now()!.name;
    setBusy(true);
    const moved = await attempt(act<{ all: number; open: number }>({ do: "deleteCategory", name: from, to }));
    if (!moved) return void setBusy(false);
    if (location.hash === categoryPage(from)) { nav.replaced = true; location.replace("#/auswertung"); }
    close();
    sayDone(goneSentence(from, to, moved));
  };

  const form = () => (
    <div class="stack">
      <button type="button" class="artpick" onClick={() => { setTarget(null); setStep("art"); }}><Picture art={shown()} letter={clean()} /><span>{t("Change picture")}</span></button>
      <Show when={fixed} fallback={<Field label={t("Name")} hint={t("Name, such as Car")} value={name()} onChange={setName} />}><p class="big center">{clean()}</p></Show>
      <Show when={taken()}><p class="note warn" role="alert">{t("That name is already taken.")}</p></Show>
      <div class="labelled"><span class="cap">{t("Subcategories")}</span>
        <Show when={subs.length > 0}>
          <div ref={(el) => reorderByGrip(el, (from, to) => setSubs(moveItem(subs, from, to)), (from, to, n) => t("{name}, place {place} of {n}", { name: subs[from].name || t("Subcategory"), place: to + 1, n }))} class="sublist">
            <For each={subs}>
              {(s) => <SubField name={s.name} art={pictureOf(s)} tint={tint()} uses={uses(s.was)} fresh={!s.was} onArt={() => { setTarget(s.key); setStep("art"); }} onChange={(v) => setSubs((x) => x.key === s.key, "name", v)} onDrop={() => setSubs(subs.filter((x) => x.key !== s.key))} />}
            </For>
          </div>
        </Show>
        <Show when={twice()}><p class="note warn" role="alert">{t("One subcategory is there twice.")}</p></Show>
        <Action label={t("Add a subcategory")} glyph="IconAdd" wide onClick={() => setSubs(subs.length, { key: Date.now(), name: "", art: undefined })} />
      </div>
      <Show when={sorts() && !fixed}><Field label={t("Belongs here")} glyph="IconKi" hint={t("What belongs here? Such as a garage")} value={words()} onChange={setWords} /></Show>
      <Show when={!old?.kind}><Field label={t("{currency} a month at most", { currency: currencySign() })} hint={t("At most per month, in {currency}", { currency: currencySign() })} value={limit()} onChange={setLimit} clean={amountOnly} number /></Show>
      <Show when={old?.kind !== "move"}>
        <div class="rows">
          <Show when={list().length} fallback={<Switch label={t("For your tax return")} art="b-paragraf" checked={tax()} onChange={setTax} />}>
            <Row name={t("For your tax return")} sub={forTax()} tile={<Tile art="b-paragraf" />} onClick={() => setStep("tax")} />
          </Show>
        </div>
      </Show>
      <div class="labelled"><span class="cap">{t("Colour")}</span>
        <TintChoice value={tint()} onChange={setTint} />
      </div>
    </div>
  );
  const parts = steps(step, (at): FrameParts => {
    switch (at) {
      case "form": return { title: old ? t("Edit category") : t("New category"), body: form(), foot: <><Show when={old && !fixed}><Drop ask={mine().length ? undefined : t("Really delete?")} disabled={busy()} onClick={() => (mine().length ? setStep("away") : drop(null))} /></Show>{saveFoot(old ? t("Save") : t("Create"), save, () => !clean() || taken() || twice() || Number.isNaN(toNumber(limit())) || busy(), old ? "IconSave" : "IconCheck")}</> };
      case "art": {
        const part = target() === null ? undefined : subs.find((s) => s.key === target());
        return { title: t("Choose a picture"), back: () => setStep("form"), body: <ArtGrid value={part ? part.art : shown()} onPick={(a) => { if (part) setSubs((s) => s.key === part.key, "art", a); else setArt(a); setStep("form"); }} /> };
      }
      case "tax": return { title: t("For your tax return"), back: () => setStep("form"), foot: <Action label={t("Done")} glyph="IconCheck" main onClick={() => setStep("form")} />, body: (
        <div class="rows">
          <Switch label={clean() ? t("Everything in {category}", { category: clean() }) : t("Everything in this category")} tile={<span class="tile art" aria-hidden="true"><Picture art={shown()} letter={clean()} /></span>} checked={tax()} onChange={setTax} />
          <For each={list()}>{(s) => <Switch label={s.name} tile={<span class="tile art" aria-hidden="true"><Picture art={pictureOf(s)} letter={s.name} tint={tint()} /></span>} checked={tax() || !!s.tax} onChange={(on) => gather(s.key, on)} />}</For>
        </div>
      ) };
      case "away": return {
        get title() { return plural(mine().length, "Where should the transaction go?", "Where should the {n} transactions go?"); },
        back: () => setStep("form"),
        body: (
          <div class="rows">
            <Show when={sorts()}><Row name={t("Let the AI sort them again")} sub={t("into your other categories")} tile={<Tile art="c-ki" />} onClick={() => drop("auto")} /></Show>
            <Row name={t("Into another category")} tile={<Tile art="tausch" />} onClick={() => setStep("into")} />
            <Row name={t("Leave without a category")} tile={<Tile art="z-fragezeichen" />} onClick={() => drop(null)} />
          </div>
        ),
      };
      case "into": return { title: t("Where should it go?"), back: () => setStep("away"), body: <OtherPick not={now()!.name} onPick={drop} /> };
      case "sorting": return { title: t("Does this fit {category}?", { category: clean() }), body: <Typing />, foot: <Action label={t("Not now")} glyph="IconClose" onClick={() => saved(clean())} /> };
    }
  });
  return <SheetFrame steady title={parts().title!} at={step()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
function goneSentence(stored: string, to: Place | "auto" | null, moved: { all: number; open: number }) {
  const name = named(stored);
  if (!moved.all) return t("{name} has been deleted.", { name });
  if (to === "auto") {
    if (moved.open) return plural(moved.open, "{name} has been deleted. 1 transaction is left without a category.", "{name} has been deleted. {n} transactions are left without a category.", { name });
    return plural(moved.all, "{name} has been deleted and 1 transaction sorted again.", "{name} has been deleted and {n} transactions sorted again.", { name });
  }
  if (!to) return plural(moved.all, "{name} has been deleted. 1 transaction now has no category.", "{name} has been deleted. {n} transactions now have no category.", { name });
  return plural(moved.all, "{name} has been deleted. 1 transaction is now in {place}.", "{name} has been deleted. {n} transactions are now in {place}.", { name, place: named(to.sub ?? to.category) });
}

const GROUPS = [...new Set(SPARE.map((x) => x.group))];
export function ArtGrid(props: { value: Art | null | undefined; onPick: (a: Art) => void; from?: typeof PICTURES; hint?: string }) {
  const [find, setFind] = createSignal("");
  const [group, setGroup] = createSignal(untrack(() => SPARE.find((x) => x.art[0] === props.value)?.group) ?? "");
  const q = () => plain(find().trim());
  const list = () => {
    const usual = props.from ?? PICTURES;
    if (q()) return [...usual, ...SPARE.map((x) => x.art)].filter(([, name, words]) => plain(`${name} ${pictureName(name)} ${words}`).includes(q()));
    return group() ? SPARE.filter((x) => x.group === group()).map((x) => x.art) : usual;
  };
  return (
    <div class="stack">
      <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={t("Search pictures")} placeholder={props.hint ?? t("For example car or garden")} value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
      <Show when={!q()}><Select label={t("Group")} hideLabel width="fill" options={[{ value: "", label: t("Suggestions") }, ...GROUPS.map((g) => ({ value: g, label: pictureName(g) }))]} value={group()} onChange={setGroup} /></Show>
      <div class="picks arts"><For each={list()}>{([art, name]) => <button type="button" aria-label={pictureName(name)} title={pictureName(name)} aria-pressed={art === props.value} onClick={() => props.onPick(art)}><Picture art={art} /></button>}</For></div>
      <Show when={!list().length}><p class="nothing">{t("There's no picture for that.")}</p></Show>
    </div>
  );
}

const TINTS = [t("Red"), t("Orange"), t("Yellow"), t("Green"), t("Turquoise"), t("Blue"), t("Purple"), t("Pink")];
/** The palette's eight and a colour of one's own behind the last swatch. */
function TintChoice(props: { value: Tint; onChange: (t: Tint) => void }) {
  let own!: HTMLButtonElement;
  const [mixing, setMixing] = createSignal(false);
  const mixed = () => (typeof props.value === "string" ? props.value : undefined);
  return (
    <div class="glim-hue-choice tints">
      <div role="radiogroup" aria-label={t("Colour")} style={{ display: "contents" }}>
        <For each={TINTS}>{(name, i) => <button type="button" role="radio" aria-label={name} title={name} aria-checked={i() === props.value} class="glim-hue-disc" onClick={() => props.onChange(i())}><span style={{ background: `var(--rb-${i()})` }} /></button>}</For>
      </div>
      <button ref={own} type="button" aria-pressed={!!mixed()} aria-label={mixed() ? t("Your own colour {colour}", { colour: mixed()! }) : t("Your own colour")} title={t("Your own colour")} class="glim-hue-disc glim-hue-disc--own" onClick={() => setMixing(!mixing())}><span style={{ background: mixed() }} /></button>
      <Show when={mixing()}><ColorPicker value={mixed() ?? RAINBOW[Number(props.value)]} anchor={own} text={COMPONENTS.colorPicker} names={false} swatches={false} onApply={(hex) => props.onChange(hex)} onClose={() => setMixing(false)} /></Show>
    </div>
  );
}

/** Rows made of fields move by their grip alone, at once and without a long press, so a finger can still mark text and scroll. */
function reorderByGrip(list: HTMLElement, onMove: (from: number, to: number) => void, moved: (from: number, to: number, count: number) => string) {
  const down = (e: PointerEvent) => {
    const grip = (e.target as Element).closest(".grip");
    if (grip && e.pointerType === "mouse") return;
    e.stopImmediatePropagation();
    if (grip) grip.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0, pointerId: e.pointerId, pointerType: "mouse", clientX: e.clientX, clientY: e.clientY }));
  };
  list.addEventListener("pointerdown", down);
  onCleanup(reorderList(list, { items: () => [...list.children] as HTMLElement[], onMove, moved }));
}

function SubField(props: { name: string; art: Art | null; tint: Tint; uses: number; fresh: boolean; onArt: () => void; onChange: (v: string) => void; onDrop: () => void }) {
  let input!: HTMLInputElement;
  const [sure, setSure] = createSignal(false);
  onMount(() => { if (props.fresh) input.focus(); });
  return (
    <div class="subfield">
      <button type="button" class="grip" aria-label={props.name ? t("Move {name}", { name: props.name }) : t("Move the subcategory")} aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown" title={t("Drag to sort")}><Glyph name="IconGrip" size={16} /></button>
      <button type="button" class="subart" aria-label={props.name ? t("Change the picture for {name}", { name: props.name }) : t("Change the picture for the subcategory")} title={t("Change picture")} onClick={() => props.onArt()}><Picture art={props.art} letter={props.name} tint={props.tint} /></button>
      <span class="field"><input ref={input} aria-label={t("Subcategory")} placeholder={t("Name")} autocomplete="off" value={props.name} onInput={(e) => props.onChange(e.currentTarget.value)} onBlur={() => setSure(false)} /><Show when={props.uses > 0 && !sure()}><span class="sb">{count(props.uses)}</span></Show></span>
      <button type="button" class={sure() ? "btn asking" : "icon boxed"} aria-label={sure() ? undefined : props.name ? t("Delete {name}", { name: props.name }) : t("Delete the subcategory")} title={sure() ? undefined : t("Delete")} onBlur={() => setSure(false)} onClick={() => (props.uses && !sure() ? setSure(true) : props.onDrop())}><Show when={sure()} fallback={<Glyph name="IconTrash" size={18} />}>{t("Really delete?")}</Show></button>
    </div>
  );
}

function OtherPick(props: { not: string; onPick: (p: Place) => void }) {
  return <div class="picks"><For each={state.categories.filter((c) => c.name !== props.not && (!c.kind || c.kind === "save"))}>{(c) => <button type="button" onClick={() => props.onPick({ category: c.name })}><CategoryTile name={c.name} big /><span>{named(c.name)}</span></button>}</For></div>;
}

export const categoryPage = (name: string) => `#/auswertung/${encodeURIComponent(name)}`;

function fittingSaid({ count: n, from, sub }: Hit) {
  const values = { transactions: count(n), category: named(from ?? ""), sub: named(sub ?? "") };
  if (sub) return t(from ? "{transactions}, so far in {category}, then in {sub}" : "{transactions}, so far without a category, then in {sub}", values);
  return t(from ? "{transactions}, so far in {category}" : "{transactions}, so far without a category", values);
}
/** What the assistant would put into a new or changed category. Nothing moves before the yes. */
export function SortInWindow(props: { id: string; hits: Hit[] }) {
  const [off, setOff] = createSignal<string[]>([]);
  const [busy, setBusy] = createSignal(false);
  const on = () => props.hits.filter((h) => !off().includes(h.name));
  const n = () => on().reduce((s, h) => s + h.count, 0);
  const take = async () => {
    const [id, moved] = [props.id, n()];
    setBusy(true);
    const done = await tell({ do: "sortIn", hits: on() });
    if (!done) return void setBusy(false);
    close();
    sayDone(plural(moved, "1 transaction is now in {place}.", "{n} transactions are now in {place}.", { place: named(id) }));
  };
  return (
    <SheetFrame title={t("Does this fit {category}?", { category: named(props.id) })} foot={<><Action label={t("Not now")} glyph="IconClose" onClick={() => { const { id } = props; close(); say(t("{name} has been saved.", { name: named(id) })); }} /><Action label={t("Move {n}", { n: n() })} glyph="IconCheck" main disabled={!n() || busy()} onClick={take} /></>}>
      <p class="said">{t("Your AI has gone through the transactions once more.")}</p>
      <div class="rows">
        <For each={props.hits}>
          {(h) => {
            const yes = () => !off().includes(h.name);
            return (
              <button type="button" role="switch" aria-checked={yes()} class="row" onClick={() => setOff(yes() ? [...off(), h.name] : off().filter((x) => x !== h.name))}>
                <span class="tx"><span class="nm">{h.name}</span><span class="sb">{fittingSaid(h)}</span></span>
                <span class="sw" aria-hidden="true"><i /></span>
              </button>
            );
          }}
        </For>
      </div>
    </SheetFrame>
  );
}

export function LimitSheet(props: { name: string }) {
  const c = held(() => state.categories, untrack(() => props.name));
  const [value, setValue] = createSignal(untrack(() => (c()?.limit ? asTyped(c()!.limit!) : "")));
  const [busy, setBusy] = createSignal(false);
  const often = () => usual(c()?.name ?? "");
  closeWithout(c);
  const put = async (limit: number | null) => {
    const { name } = c()!;
    setBusy(true);
    const done = await tell({ do: "limit", category: name, limit });
    if (!done) return void setBusy(false);
    close();
    say(limit ? t("{name}: {amount} a month at most.", { name: named(name), amount: exact(limit) }) : t("{name} no longer has a limit.", { name: named(name) }));
  };
  return (
    <SheetFrame title={named(c()?.name ?? props.name)} foot={<><Show when={c()?.limit}><Drop label={t("Remove")} ask={t("Really remove?")} disabled={busy()} onClick={() => put(null)} /></Show>{saveFoot(t("Save"), () => put(toNumber(value())), () => !(toNumber(value()) > 0) || busy())}</>}>
      <div class="stack">
        <AmountInput label={t("Monthly limit")} placeholder="0" value={value()} onChange={setValue} />
        <p class="quiet center">{often() === null ? t("a month at most") : t("a month at most, usually it is about {amount}", { amount: euros(often()!) })}</p>
      </div>
    </SheetFrame>
  );
}

export function Categories() {
  const [busy, setBusy] = createSignal(false);
  const row = (c: Category) => <Row name={named(c.name)} tile={<CategoryTile name={c.name} />} value={c.limit ? exact(c.limit) : undefined} under={c.limit ? t("a month") : undefined} onClick={() => open({ kind: "category", id: c.name })} />;
  const mine = () => state.categories.filter((c) => !c.kind);
  const more = () => OPTIONAL.filter((o) => !state.categories.some((c) => c.name === o.name || c.name === named(o.name)));
  const take = async (o: (typeof OPTIONAL)[number]) => {
    setBusy(true);
    if (await tell({ do: "addCategories", categories: [fromEntry(o)] })) say(t("{name} has been added.", { name: named(o.name) }));
    setBusy(false);
  };
  return (
    <div class="stack gap cats">
      <Card title={t("Your categories")} hueIndex={1}>
        <Show when={mine().length} fallback={<EmptyState nested art="empty" title={t("No categories yet.")} />}><div class="rows"><For each={mine()}>{row}</For></div></Show>
      </Card>
      <Show when={more().length > 0}>
        <Card title={t("You can add these")} hueIndex={2}>
          <div class="rows"><For each={more()}>{(o) => <Row name={named(o.name)} tile={<span class="tile art" aria-hidden="true"><Picture art={o.art} /></span>} end={<Action label={t("Add|a category")} glyph="IconAdd" disabled={busy()} onClick={() => take(o)} />} />}</For></div>
        </Card>
      </Show>
      <Card title={t("Income|all of it")} hueIndex={3}><div class="rows"><For each={state.categories.filter((c) => c.kind === "in")}>{row}</For></div></Card>
      <Card title={t("Everything else")} hueIndex={5}><div class="rows"><For each={state.categories.filter((c) => c.kind && c.kind !== "in")}>{row}</For></div></Card>
      <Action label={t("New category")} glyph="IconAdd" main wide onClick={() => open({ kind: "category" })} />
    </div>
  );
}
