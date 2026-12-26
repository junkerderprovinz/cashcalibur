import { For, Show, createSignal, onCleanup, onMount, untrack } from "solid-js";
import { createStore } from "solid-js/store";
import { RAINBOW, componentText, moveItem, reorderList } from "@glimstone/core";
import { Card, ColorPicker, EmptyState } from "@glimstone/solid";
import { Select } from "@glimstone/solid/Select";
import { OPTIONAL } from "./catalog.ts";
import { PICTURES, fromEntry, type Art, type Category, type Tint } from "./data.ts";
import { AmountInput, Field, amountOnly } from "./fields.tsx";
import { asTyped, count, currencySign, euros, exact, joined, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { SPARE, guess, plain } from "./guess.ts";
import { onlyChanges } from "./merge.ts";
import { act, state, type Hit, type Place } from "./state.ts";
import { attempt, bookingOf, close, closeWithout, held, open, say, sayDone, sortBooking, tell, useSent, usual } from "./store.ts";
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
      <For each={state.categories.filter((c) => props.income || !c.kind || c.kind === "save")}>{(c) => <button type="button" aria-pressed={c.name === props.value?.category} onClick={() => pick(c)}><CategoryTile name={c.name} big /><span>{c.name}</span></button>}</For>
      <Show when={props.onNew}><button type="button" onClick={() => props.onNew!()}><span class="tile art big plus" aria-hidden="true"><Glyph name="IconAdd" size={24} /></span><span>Neue Kategorie</span></button></Show>
    </div>
  );
  return (
    <Show when={chosen()} fallback={all()}>
      {(c) => {
        const on = (sub: string) => props.value?.category === c().name && props.value.sub === sub;
        return (
          <div class="stack">
            <Show when={!props.only}><Row name={c().name} sub="Zurück zu allen Kategorien" back tile={<CategoryTile name={c().name} />} onClick={() => setAt(null)} /></Show>
            <div class="picks">
              <button type="button" onClick={() => props.onPick({ category: c().name })}><CategoryTile name={c().name} big /><span>Nur {c().name}</span></button>
              <For each={c().subs}>{(s) => <button type="button" aria-pressed={on(s.name)} onClick={() => props.onPick({ category: c().name, sub: s.name })}><CategoryTile name={c().name} sub={s.name} big /><span>{s.name}</span></button>}</For>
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
  const [name, setName] = createSignal(old?.name ?? "");
  const [art, setArt] = createSignal<Art | null | undefined>(old?.art);
  const [tint, setTint] = createSignal<Tint>(old?.hue ?? untrack(() => state.categories.length % 8));
  const [limit, setLimit] = createSignal(old?.limit ? asTyped(old.limit) : "");
  const [words, setWords] = createSignal(old?.words ?? "");
  const [subs, setSubs] = createStore<Part[]>((old?.subs ?? []).map((s, key) => ({ key, was: s.name, name: s.name, art: s.art, tax: s.tax })));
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
  const taken = () => !busy() && !!clean() && [...state.categories.filter((c) => c !== now()).map((c) => c.name), "Ohne Kategorie"].some((n) => same(n, clean()));
  const list = () => subs.map((s) => ({ ...s, name: s.name.trim() })).filter((s) => s.name);
  const twice = () => list().some((s, i, all) => all.findIndex((x) => same(x.name, s.name)) !== i);
  const mine = () => (old ? state.bookings.filter((b) => b.category === now()?.name) : []);
  const uses = (sub?: string) => (sub ? mine().filter((b) => b.sub === sub).length : 0);
  const sorts = () => state.ki.on && state.ki.sort;
  const saved = (name: string) => { close(); say(old ? `${name} ist gespeichert.` : `${name} ist angelegt.`); };
  const typed = () => ({ name: clean(), limit: toNumber(limit()) || null, tax: tax(), art: shown(), hue: tint(), subs: list().map((s) => ({ name: s.name, art: pictureOf(s), tax: !!s.tax, was: s.was })), words: words().trim() });
  const opened = untrack(typed);
  /** Without one of its parts the whole becomes the others. */
  const gather = (key: number, on: boolean) => {
    if (tax()) setSubs({}, "tax", true);
    setTax(false);
    setSubs((s) => s.key === key, "tax", on);
  };
  const forTax = () => { const parts = list().filter((s) => s.tax).map((s) => s.name); return tax() ? "Alles" : parts.length ? `Nur ${joined(parts)}` : "Nichts davon"; };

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
      <button type="button" class="artpick" onClick={() => { setTarget(null); setStep("art"); }}><Picture art={shown()} letter={clean()} /><span>Bild ändern</span></button>
      <Show when={fixed} fallback={<Field label="Name" hint="Name, etwa Auto" value={name()} onChange={setName} />}><p class="big center">{clean()}</p></Show>
      <Show when={taken()}><p class="note warn" role="alert">Den Namen gibt es schon.</p></Show>
      <div class="labelled"><span class="cap">Unterkategorien</span>
        <Show when={subs.length > 0}>
          <div ref={(el) => reorderByGrip(el, (from, to) => setSubs(moveItem(subs, from, to)), (from, to, n) => `${subs[from].name || "Unterkategorie"}, Platz ${to + 1} von ${n}`)} class="sublist">
            <For each={subs}>
              {(s) => <SubField name={s.name} art={pictureOf(s)} tint={tint()} uses={uses(s.was)} fresh={!s.was} onArt={() => { setTarget(s.key); setStep("art"); }} onChange={(v) => setSubs((x) => x.key === s.key, "name", v)} onDrop={() => setSubs(subs.filter((x) => x.key !== s.key))} />}
            </For>
          </div>
        </Show>
        <Show when={twice()}><p class="note warn" role="alert">Eine Unterkategorie steht doppelt da.</p></Show>
        <Action label="Unterkategorie hinzufügen" glyph="IconAdd" wide onClick={() => setSubs(subs.length, { key: Date.now(), name: "", art: undefined })} />
      </div>
      <Show when={sorts() && !fixed}><Field label="Gehört dazu" glyph="IconKi" hint="Was gehört dazu? Etwa Werkstatt" value={words()} onChange={setWords} /></Show>
      <Show when={!old?.kind}><Field label={`${currencySign()} höchstens im Monat`} hint={`Höchstens im Monat, in ${currencySign()}`} value={limit()} onChange={setLimit} clean={amountOnly} number /></Show>
      <Show when={old?.kind !== "move"}>
        <div class="rows">
          <Show when={list().length} fallback={<Switch label="Für die Steuer" art="b-paragraf" checked={tax()} onChange={setTax} />}>
            <Row name="Für die Steuer" sub={forTax()} tile={<Tile art="b-paragraf" />} onClick={() => setStep("tax")} />
          </Show>
        </div>
      </Show>
      <div class="labelled"><span class="cap">Farbe</span>
        <TintChoice value={tint()} onChange={setTint} />
        <p class="from">In dieser Farbe erkennst du die Kategorie in Balken und Diagrammen.</p>
      </div>
    </div>
  );
  const parts = steps(step, (at): FrameParts => {
    switch (at) {
      case "form": return { title: old ? "Kategorie bearbeiten" : "Neue Kategorie", body: form(), foot: <><Show when={old && !fixed}><Drop ask={mine().length ? undefined : "Wirklich löschen?"} disabled={busy()} onClick={() => (mine().length ? setStep("away") : drop(null))} /></Show>{saveFoot(old ? "Speichern" : "Anlegen", save, () => !clean() || taken() || twice() || Number.isNaN(toNumber(limit())) || busy(), old ? "IconSave" : "IconCheck")}</> };
      case "art": {
        const part = target() === null ? undefined : subs.find((s) => s.key === target());
        return { title: "Bild wählen", back: () => setStep("form"), body: <ArtGrid value={part ? part.art : shown()} onPick={(a) => { if (part) setSubs((s) => s.key === part.key, "art", a); else setArt(a); setStep("form"); }} /> };
      }
      case "tax": return { title: "Für die Steuer", back: () => setStep("form"), foot: <Action label="Fertig" glyph="IconCheck" main onClick={() => setStep("form")} />, body: (
        <div class="rows">
          <Switch label={`Alles in ${clean() || "dieser Kategorie"}`} tile={<span class="tile art" aria-hidden="true"><Picture art={shown()} letter={clean()} /></span>} checked={tax()} onChange={setTax} />
          <For each={list()}>{(s) => <Switch label={s.name} tile={<span class="tile art" aria-hidden="true"><Picture art={pictureOf(s)} letter={s.name} tint={tint()} /></span>} checked={tax() || !!s.tax} onChange={(on) => gather(s.key, on)} />}</For>
        </div>
      ) };
      case "away": return {
        get title() { return `Wohin mit ${mine().length === 1 ? "der Buchung" : `den ${mine().length} Buchungen`}?`; },
        back: () => setStep("form"),
        body: (
          <div class="rows">
            <Show when={sorts()}><Row name="Die KI verteilt sie neu" sub="auf deine übrigen Kategorien" tile={<Tile art="c-ki" />} onClick={() => drop("auto")} /></Show>
            <Row name="In eine andere Kategorie" tile={<Tile art="tausch" />} onClick={() => setStep("into")} />
            <Row name="Ohne Kategorie lassen" tile={<Tile art="z-fragezeichen" />} onClick={() => drop(null)} />
          </div>
        ),
      };
      case "into": return { title: "Wohin damit?", back: () => setStep("away"), body: <OtherPick not={now()!.name} onPick={drop} /> };
      case "sorting": return { title: `Passt das zu ${clean()}?`, body: <Typing />, foot: <Action label="Nicht jetzt" glyph="IconClose" onClick={() => saved(clean())} /> };
    }
  });
  return <SheetFrame steady title={parts().title!} at={step()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
function goneSentence(name: string, to: Place | "auto" | null, moved: { all: number; open: number }) {
  if (!moved.all) return `${name} ist gelöscht.`;
  if (to === "auto") return moved.open ? `${name} ist gelöscht. ${count(moved.open)} ${moved.open === 1 ? "bleibt" : "bleiben"} ohne Kategorie.` : `${name} ist gelöscht, ${count(moved.all)} neu verteilt.`;
  return `${name} ist gelöscht. ${count(moved.all)} ${moved.all === 1 ? "liegt" : "liegen"} jetzt ${to ? `bei ${to.sub ?? to.category}` : "ohne Kategorie da"}.`;
}

const GROUPS = [...new Set(SPARE.map((x) => x.group))];
export function ArtGrid(props: { value: Art | null | undefined; onPick: (a: Art) => void; from?: typeof PICTURES; hint?: string }) {
  const [find, setFind] = createSignal("");
  const [group, setGroup] = createSignal(untrack(() => SPARE.find((x) => x.art[0] === props.value)?.group) ?? "");
  const q = () => plain(find().trim());
  const list = () => {
    const usual = props.from ?? PICTURES;
    if (q()) return [...usual, ...SPARE.map((x) => x.art)].filter(([, name, words]) => plain(`${name} ${words}`).includes(q()));
    return group() ? SPARE.filter((x) => x.group === group()).map((x) => x.art) : usual;
  };
  return (
    <div class="stack">
      <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label="Bilder durchsuchen" placeholder={props.hint ?? "Zum Beispiel Auto oder Garten"} value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
      <Show when={!q()}><Select label="Gruppe" hideLabel width="fill" options={[{ value: "", label: "Vorschläge" }, ...GROUPS.map((g) => ({ value: g, label: g }))]} value={group()} onChange={setGroup} /></Show>
      <div class="picks arts"><For each={list()}>{([art, name]) => <button type="button" aria-label={name} title={name} aria-pressed={art === props.value} onClick={() => props.onPick(art)}><Picture art={art} /></button>}</For></div>
      <Show when={!list().length}><p class="nothing">Dazu gibt es kein Bild.</p></Show>
    </div>
  );
}

const TINTS = ["Rot", "Orange", "Gelb", "Grün", "Türkis", "Blau", "Violett", "Pink"];
/** The palette's eight and a colour of one's own behind the last swatch. */
function TintChoice(props: { value: Tint; onChange: (t: Tint) => void }) {
  let own!: HTMLButtonElement;
  const [mixing, setMixing] = createSignal(false);
  const mixed = () => (typeof props.value === "string" ? props.value : undefined);
  return (
    <div class="glim-hue-choice tints">
      <div role="radiogroup" aria-label="Farbe" style={{ display: "contents" }}>
        <For each={TINTS}>{(name, i) => <button type="button" role="radio" aria-label={name} title={name} aria-checked={i() === props.value} class="glim-hue-disc" onClick={() => props.onChange(i())}><span style={{ background: `var(--rb-${i()})` }} /></button>}</For>
      </div>
      <button ref={own} type="button" aria-pressed={!!mixed()} aria-label={mixed() ? `Eigene Farbe ${mixed()}` : "Eigene Farbe"} title="Eigene Farbe" class="glim-hue-disc glim-hue-disc--own" onClick={() => setMixing(!mixing())}><span style={{ background: mixed() }} /></button>
      <Show when={mixing()}><ColorPicker value={mixed() ?? RAINBOW[Number(props.value)]} anchor={own} text={componentText("de").colorPicker} names={false} swatches={false} onApply={(hex) => props.onChange(hex)} onClose={() => setMixing(false)} /></Show>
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
      <button type="button" class="grip" aria-label={`${props.name || "Unterkategorie"} verschieben`} aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown" title="Ziehen zum Sortieren"><Glyph name="IconGrip" size={16} /></button>
      <button type="button" class="subart" aria-label={`Bild für ${props.name || "die Unterkategorie"} ändern`} title="Bild ändern" onClick={() => props.onArt()}><Picture art={props.art} letter={props.name} tint={props.tint} /></button>
      <span class="field"><input ref={input} aria-label="Unterkategorie" placeholder="Name" autocomplete="off" value={props.name} onInput={(e) => props.onChange(e.currentTarget.value)} onBlur={() => setSure(false)} /><Show when={props.uses > 0 && !sure()}><span class="sb">{count(props.uses)}</span></Show></span>
      <button type="button" class={sure() ? "btn asking" : "icon boxed"} aria-label={sure() ? undefined : `${props.name || "Unterkategorie"} löschen`} title={sure() ? undefined : "Löschen"} onBlur={() => setSure(false)} onClick={() => (props.uses && !sure() ? setSure(true) : props.onDrop())}><Show when={sure()} fallback={<Glyph name="IconTrash" size={18} />}>Wirklich löschen?</Show></button>
    </div>
  );
}

function OtherPick(props: { not: string; onPick: (p: Place) => void }) {
  return <div class="picks"><For each={state.categories.filter((c) => c.name !== props.not && (!c.kind || c.kind === "save"))}>{(c) => <button type="button" onClick={() => props.onPick({ category: c.name })}><CategoryTile name={c.name} big /><span>{c.name}</span></button>}</For></div>;
}

export const categoryPage = (name: string) => `#/auswertung/${encodeURIComponent(name)}`;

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
    sayDone(`${count(moved)} ${moved === 1 ? "zählt" : "zählen"} jetzt zu ${id}.`);
  };
  return (
    <SheetFrame title={`Passt das zu ${props.id}?`} foot={<><Action label="Nicht jetzt" glyph="IconClose" onClick={() => { const { id } = props; close(); say(`${id} ist gespeichert.`); }} /><Action label={`${n()} übernehmen`} glyph="IconCheck" main disabled={!n() || busy()} onClick={take} /></>}>
      <p class="said">Deine KI hat die Buchungen noch einmal durchgesehen.</p>
      <div class="rows">
        <For each={props.hits}>
          {(h) => {
            const yes = () => !off().includes(h.name);
            return (
              <button type="button" role="switch" aria-checked={yes()} class="row" onClick={() => setOff(yes() ? [...off(), h.name] : off().filter((x) => x !== h.name))}>
                <span class="tx"><span class="nm">{h.name}</span><span class="sb">{count(h.count)}, {h.from ? `bisher ${h.from}` : "bisher ohne Kategorie"}{h.sub ? `, dann ${h.sub}` : ""}</span></span>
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
    say(limit ? `${name}: höchstens ${exact(limit)} im Monat.` : `${name} hat kein Limit mehr.`);
  };
  return (
    <SheetFrame title={c()?.name ?? props.name} foot={<><Show when={c()?.limit}><Drop label="Entfernen" ask="Wirklich entfernen?" disabled={busy()} onClick={() => put(null)} /></Show>{saveFoot("Speichern", () => put(toNumber(value())), () => !(toNumber(value()) > 0) || busy())}</>}>
      <div class="stack">
        <AmountInput label="Limit im Monat" placeholder="0" value={value()} onChange={setValue} />
        <p class="quiet center">höchstens im Monat<Show when={often() !== null}>, sonst sind es etwa {euros(often()!)}</Show></p>
      </div>
    </SheetFrame>
  );
}

export function Categories() {
  const [busy, setBusy] = createSignal(false);
  const row = (c: Category) => <Row name={c.name} tile={<CategoryTile name={c.name} />} value={c.limit ? exact(c.limit) : undefined} under={c.limit ? "im Monat" : undefined} onClick={() => open({ kind: "category", id: c.name })} />;
  const mine = () => state.categories.filter((c) => !c.kind);
  const more = () => OPTIONAL.filter((o) => !state.categories.some((c) => c.name === o.name));
  const take = async (o: (typeof OPTIONAL)[number]) => {
    setBusy(true);
    if (await tell({ do: "addCategories", categories: [fromEntry(o)] })) say(`${o.name} ist dabei.`);
    setBusy(false);
  };
  return (
    <div class="stack gap cats">
      <Card title="Deine Kategorien" hueIndex={1}>
        <Show when={mine().length} fallback={<EmptyState nested art="empty" title="Noch keine Kategorie da." />}><div class="rows"><For each={mine()}>{row}</For></div></Show>
      </Card>
      <Show when={more().length > 0}>
        <Card title="Kannst du dazunehmen" hueIndex={2}>
          <div class="rows"><For each={more()}>{(o) => <Row name={o.name} tile={<span class="tile art" aria-hidden="true"><Picture art={o.art} /></span>} end={<Action label="Dazu" glyph="IconAdd" disabled={busy()} onClick={() => take(o)} />} />}</For></div>
        </Card>
      </Show>
      <Card title="Einnahmen" hueIndex={3}><div class="rows"><For each={state.categories.filter((c) => c.kind === "in")}>{row}</For></div></Card>
      <Card title="Alles andere" hueIndex={5}><div class="rows"><For each={state.categories.filter((c) => c.kind && c.kind !== "in")}>{row}</For></div></Card>
      <Action label="Neue Kategorie" glyph="IconAdd" main wide onClick={() => open({ kind: "category" })} />
    </div>
  );
}
