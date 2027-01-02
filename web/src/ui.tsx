import { For, Show, children, createContext, createEffect, createMemo, createSignal, on, onCleanup, onMount, untrack, useContext, type Accessor, type JSX } from "solid-js";
import { hueStyle, hueVars } from "@glimstone/core";
import { InfoBubble, Selector } from "@glimstone/solid";
import { type Art, type Booking, type Tint } from "./data.ts";
import { currencySign, money, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { named, t } from "./i18n.ts";
import { look } from "./look.ts";
import { addressOf, pictureOf } from "./pictures.ts";
import { useInStrip } from "./swipe.tsx";
import { set, state } from "./state.ts";
import { backFor, close, kindOf, nameOfBooking, noteOf, open, routeOf } from "./store.ts";

export type Width = "phone" | "tablet" | "desk";
export const WidthOf = createContext<Accessor<Width>>((): Width => "phone");
export const useWidth = () => useContext(WidthOf);
export const go = (to: string) => { location.hash = `/${to}`; };
/** Set when a page only got a new address, so the way back and an open window stay as they are. */
export const nav = { replaced: false };

export const hue = (i: Tint | undefined): JSX.CSSProperties | undefined => (typeof i === "string" ? hueStyle(i) : i === undefined ? undefined : hueVars(i));

/** `art` stands for a thing, a glyph for something the app does. */
export function Tile(props: { glyph?: string; tint?: Tint; text?: string; art?: Art }) {
  return (
    <Show when={props.art} fallback={<span class={props.tint === undefined ? "tile" : "tile glim-hue-own"} style={hue(props.tint)} aria-hidden="true">{props.glyph ? <Glyph name={props.glyph} size={20} /> : props.text}</span>}>
      {(art) => <span class="tile art" aria-hidden="true"><Picture art={art()} /></span>}
    </Show>
  );
}
/** A subcategory shows its own picture, or that of its category while it has none. */
export function CategoryTile(props: { name: string | null; sub?: string; big?: boolean }) {
  const c = () => state.categories.find((x) => x.name === props.name);
  const part = () => c()?.subs.find((s) => s.name === props.sub);
  return <span class={props.big ? "tile art big" : "tile art"} aria-hidden="true"><Picture art={c() ? (part()?.art ?? c()!.art) : "z-fragezeichen"} letter={named(part()?.name ?? c()?.name ?? "")} tint={c()?.hue} /></span>;
}
/** A booking shows what was bought where that is known, otherwise its category. */
export function BookingTile(props: { b: Booking }) {
  return <Show when={pictureOf(props.b)} fallback={<CategoryTile name={props.b.category} sub={props.b.sub} />}>{(art) => <Tile art={art()} />}</Show>;
}
/** A category's picture, or its first letter while it has none. */
export function Picture(props: { art: Art | null; letter?: string; tint?: Tint }) {
  return (
    <Show when={addressOf(props.art)} fallback={<span class={props.tint === undefined ? "letter" : "letter glim-hue-own"} style={hue(props.tint)}>{props.letter?.trim().charAt(0).toUpperCase() || "?"}</span>}>
      {(src) => <img src={src()} alt="" draggable={false} loading="lazy" />}
    </Show>
  );
}

export interface RowProps {
  name: JSX.Element; sub?: JSX.Element; value?: JSX.Element; under?: JSX.Element; tile?: JSX.Element; end?: JSX.Element;
  /** Hears the row itself, which an account needs to grow out of. `mark` names that account. Whether a row can be pressed is settled when it is drawn. */
  onClick?: (row: HTMLElement) => void; mark?: string; back?: boolean; picked?: boolean; onHold?: () => void; ask?: boolean; below?: JSX.Element; plain?: boolean; class?: string;
}
export function Row(props: RowProps) {
  const sub = children(() => props.sub);
  const value = children(() => props.value);
  const under = children(() => props.under);
  const end = children(() => props.end);
  const inner = () => (
    <>
      <Show when={props.back}><span class="chev" aria-hidden="true"><Glyph name="IconBack" size={18} /></span></Show>
      {props.tile}
      <span class="tx"><span class="nm">{props.name}</span><Show when={sub()}><span class={props.ask ? "sb ask" : "sb"}>{sub()}</span></Show>{props.below}</span>
      <Show when={value() !== undefined || under()}><span class="val"><span class="glim-num">{value()}</span><Show when={under()}><span class="sb">{under()}</span></Show></span></Show>
      {end()}
      <Show when={props.onClick && !props.plain && !end() && !props.back}><span class="chev" aria-hidden="true"><Glyph name="IconForward" size={14} /></span></Show>
    </>
  );
  if (!untrack(() => props.onClick)) return <div class={`row ${props.class ?? ""}`}>{inner()}</div>;
  let held = 0;
  let skip = false;
  const drop = () => clearTimeout(held);
  onCleanup(drop);
  const key = (e: KeyboardEvent) => {
    if (!props.onHold || !((e.shiftKey && (e.key === "Enter" || e.key === "F10")) || e.key === "ContextMenu")) return;
    e.preventDefault();
    if (!e.repeat) props.onHold();
  };
  return (
    <button
      type="button"
      class={`row ${props.picked ? "picked" : ""} ${props.class ?? ""}`}
      aria-pressed={props.picked}
      aria-keyshortcuts={props.onHold ? "Shift+Enter" : undefined}
      data-konto={props.mark}
      onClick={(e) => { if (skip) skip = false; else props.onClick!(e.currentTarget); }}
      onPointerDown={() => { skip = false; if (props.onHold) held = window.setTimeout(() => { skip = true; props.onHold!(); }, 450); }}
      onPointerUp={drop}
      onPointerLeave={drop}
      onPointerCancel={drop}
      onContextMenu={(e) => { if (props.onHold) e.preventDefault(); }}
      onKeyDown={key}
    >
      {inner()}
    </button>
  );
}

export function BookingRow(props: { b: Booking; day?: string; onOpen?: () => void; picked?: boolean; pickable?: boolean }) {
  const picking = () => !!props.pickable && state.picked.length > 0;
  const back = () => props.b.amount > 0 && !!props.b.category && !kindOf(props.b.category);
  const place = () => routeOf(props.b) ?? (props.b.fix ? t("Balance adjusted") : named(props.b.sub ?? props.b.category ?? "") || t("Choose a category"));
  const note = createMemo(() => noteOf(props.b));
  const returned = () => (props.b.amount < 0 ? backFor(props.b.id).reduce((s, x) => s + x.amount, 0) : 0);
  const share = () => props.b.others !== undefined && t("Your share {amount}", { amount: money(Math.max(0, -props.b.amount - returned() - props.b.others)) });
  const toggle = () => set({ picked: state.picked.includes(props.b.id) ? state.picked.filter((x) => x !== props.b.id) : [...state.picked, props.b.id] });
  const sub = () => {
    if (props.day) return routeOf(props.b) ? `${routeOf(props.b)}, ${props.day}` : props.day;
    return props.b.split ? t("{place}, part of {amount}", { place: place(), amount: money(Math.abs(props.b.split.sum)) }) : back() ? t("Money back, {place}", { place: place() }) : place();
  };
  return (
    <Row
      name={nameOfBooking(props.b)}
      sub={sub()}
      ask={!props.day && !props.b.category && !props.b.fix}
      tile={props.b.fix ? <Tile art="a-waage" /> : <BookingTile b={props.b} />}
      below={<Show when={note().text}><span class="noted"><Glyph name={note().ki ? "IconKi" : "IconNote"} size={13} /><span>{note().text}</span></span></Show>}
      value={<span class={props.b.aside ? "quiet" : undefined}>{signed(props.b.amount)}</span>}
      under={share() || (returned() > 0 ? t("{amount} back", { amount: money(returned()) }) : undefined)}
      picked={picking() ? state.picked.includes(props.b.id) : props.picked}
      plain={picking()}
      onHold={props.pickable ? toggle : undefined}
      onClick={() => (picking() ? toggle() : props.onOpen ? props.onOpen() : open({ kind: "booking", id: props.b.id }))}
    />
  );
}

const part = (share: number) => Math.min(1, Math.max(0, share));
export function Bar(props: { share: number; tint?: Tint; mark?: number; over?: boolean }) {
  return (
    <span class={`bar${props.tint === undefined ? "" : " glim-hue-own"}${props.over ? " over" : ""}`} style={hue(props.tint)} aria-hidden="true">
      <i style={{ width: `${part(props.share) * 100}%` }} />
      <Show when={props.mark}><b style={{ "inset-inline-start": `${props.mark! * 100}%` }} /></Show>
    </span>
  );
}

const dash = (r: number, share: number) => `${part(share) * 2 * Math.PI * r} ${2 * Math.PI * r}`;
export function Ring(props: { share: number; tint: Tint; name: string; over: boolean }) {
  return (
    <span class={props.over ? "ring glim-hue-own over" : "ring glim-hue-own"} style={hue(props.tint)} aria-hidden="true">
      <svg viewBox="0 0 58 58"><circle cx="29" cy="29" r="25" /><circle class="on" cx="29" cy="29" r="25" stroke-dasharray={dash(25, props.share)} /></svg>
      <CategoryTile name={props.name} />
    </span>
  );
}

/** A picture inside the ring that shows how far it is. */
export function PicRing(props: { share: number; art: Art; name: string }) {
  return (
    <span class="picring" aria-hidden="true">
      <svg viewBox="0 0 96 96"><circle cx="48" cy="48" r="44" /><circle class="on" cx="48" cy="48" r="44" stroke-dasharray={dash(44, props.share)} /></svg>
      <Picture art={props.art} letter={props.name} />
    </span>
  );
}
/** The course of a figure in a card, only to look at. */
export function Spark(props: { values: number[] }) {
  const y = (v: number) => {
    const [low, top] = [Math.min(...props.values) * 0.96, Math.max(...props.values) * 1.01];
    return 100 - ((v - low) / (top - low || 1)) * 100;
  };
  const line = createMemo(() => props.values.map((v, i) => `${i ? "L" : "M"}${(i / Math.max(1, props.values.length - 1)) * 1000} ${y(v)}`).join(""));
  return (
    <span class="spark" aria-hidden="true">
      <svg viewBox="0 0 1000 100" preserveAspectRatio="none"><path class="area" d={`${line()}V100H0Z`} /><path d={line()} /></svg>
      <i style={{ "inset-inline-start": "100%", top: `${y(props.values.at(-1) ?? 0)}%` }} />
    </span>
  );
}

export function Limited<T>(props: { items: T[]; all: string; render: (t: T) => JSX.Element; to?: () => void; first?: number }) {
  const [more, setMore] = createSignal(false);
  const first = () => props.first ?? 4;
  return (
    <>
      <div class="rows"><For each={more() ? props.items : props.items.slice(0, first())}>{(t) => props.render(t)}</For></div>
      <Show when={props.items.length > first() && !more()}><Action label={`${props.all} (${props.items.length})`} glyph="IconViewList" onClick={() => (props.to ? props.to() : setMore(true))} wide /></Show>
    </>
  );
}

export function Action(props: { label: string; glyph: string; onClick: () => void; main?: boolean; wide?: boolean; ask?: string; disabled?: boolean; class?: string }) {
  const [asking, setAsking] = createSignal(false);
  let button!: HTMLButtonElement;
  createEffect(() => {
    if (!asking()) return;
    const t = setTimeout(() => setAsking(false), 4000);
    onCleanup(() => clearTimeout(t));
  });
  const press = () => {
    if (props.ask && !asking()) {
      button.style.setProperty("--rest", `${button.offsetWidth}px`);
      return void setAsking(true);
    }
    setAsking(false);
    props.onClick();
  };
  return (
    <button ref={button} type="button" disabled={props.disabled} title={look().labels === "glyph" ? props.label : undefined} class={`btn${props.main ? " main" : ""}${props.main && props.wide ? " glim-hue" : ""}${props.wide ? " wide" : ""}${asking() ? " asking" : ""} ${props.class ?? ""}`} onClick={press}>
      <Glyph name={props.glyph} size={16} /><span class="lb">{asking() ? props.ask : props.label}</span>
    </button>
  );
}

/** The way to get rid of what a window shows. It stands first in the foot and stays under the finger while it asks. */
export const Drop = (props: { label?: string; ask?: string; disabled?: boolean; onClick: () => void }) => <Action label={props.label ?? t("Delete")} ask={props.ask} glyph="IconTrash" class="away" disabled={props.disabled} onClick={() => props.onClick()} />;
export const Shut = () => <Action label={t("Close")} glyph="IconClose" onClick={close} />;

export function Seg(props: { label: string; items: [id: string, name: string, glyph?: string][]; value: string; onChange: (id: string) => void }) {
  const items = createMemo(() => props.items.map(([id, name, glyph]) => ({ id, label: name, glyph: glyph ? () => <Glyph name={glyph} size={16} /> : undefined })));
  return <Selector label={props.label} items={items()} value={props.value} onChange={(id) => props.onChange(id)} labels={props.items.some((i) => i[2]) ? "textGlyph" : "text"} equalWidth hue={false} />;
}

/** An explanation behind an (i). It can stand in a button, which then hears nothing of a tap on it. */
export const Hint = (props: { tip: string }) => <span class="hint" onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}><InfoBubble tip={props.tip} /></span>;
/** The heading of a few rows or a field, with what there is to explain about them. */
export const Cap = (props: { children: JSX.Element; hint: string }) => <span class="cap">{props.children}<Hint tip={props.hint} /></span>;

export function Switch(props: { label: string; sub?: string; hint?: string; checked: boolean; onChange: (on: boolean) => void; art?: Art; tile?: JSX.Element }) {
  return (
    <button type="button" role="switch" aria-label={props.hint ? props.label : undefined} aria-checked={props.checked} class="row" onClick={() => props.onChange(!props.checked)}>
      <Show when={props.art} fallback={props.tile}><Tile art={props.art} /></Show>
      <span class="tx"><span class="nm">{props.label}<Show when={props.hint}>{(tip) => <Hint tip={tip()} />}</Show></span><Show when={props.sub}><span class="sb">{props.sub}</span></Show></span>
      <span class="sw" aria-hidden="true"><i /></span>
    </button>
  );
}

/** A fact with a third entry can be pressed. */
export function Facts(props: { list: [string, JSX.Element, (() => void)?][] }) {
  return <dl class="facts"><For each={props.list}>{([k, v, press]) => <div><dt>{k}</dt><dd class="glim-num"><Show when={press} fallback={v}><button type="button" aria-label={t("Change {what}", { what: k })} onClick={() => press!()}>{v}<Glyph name="IconForward" size={14} /></button></Show></dd></div>}</For></dl>;
}

export interface FrameParts { title?: string; hint?: string; body: JSX.Element; foot?: JSX.Element; back?: () => void; at?: string; roomy?: boolean }
/** The parts of a window for the step it is at. Only another step draws them anew, so a field keeps its focus while somebody types. A step may have steps of its own. */
export function steps<T>(step: Accessor<T>, draw: (step: T) => FrameParts | Accessor<FrameParts>): Accessor<FrameParts> {
  const drawn = createMemo(on(step, (at) => { const parts = draw(at); return typeof parts === "function" ? parts : () => parts; }));
  return () => drawn()();
}
/** Where the first of several windows in a row was opened. */
let opener: { button: HTMLElement; row: HTMLElement; at: number } | undefined;
function noteOpener() {
  const button = document.activeElement as HTMLElement;
  if (button.closest(".body")) opener = { button, row: button.parentElement!, at: [...button.parentElement!.children].indexOf(button) };
}
/** Gives the focus back once the page takes it again. A row that was drawn anew meanwhile is found by its place. */
const giveBack = () => queueMicrotask(() => {
  if (state.sheet || !opener) return;
  const { button, row, at } = opener;
  opener = undefined;
  ((button.isConnected ? button : row.children[at]) as HTMLElement | undefined)?.focus({ preventScroll: true });
});
/** Slides up over the app on a phone and stands in the middle where there is room. A `steady` one keeps its height through all of its steps, `at` names the step. A `roomy` one takes all the room there is and brings its own buttons. */
export function SheetFrame(props: { title: string; hint?: string; children: JSX.Element; foot?: JSX.Element; back?: () => void; steady?: boolean; roomy?: boolean; at?: string }) {
  let box!: HTMLDivElement;
  let body!: HTMLDivElement;
  const foot = children(() => props.foot);
  createEffect(on(() => props.at ?? props.title, () => {
    body.scrollTop = 0;
    if (document.activeElement === document.body) box.focus({ preventScroll: true });
  }, { defer: true }));
  onMount(() => {
    noteOpener();
    if (!box.contains(document.activeElement)) box.focus({ preventScroll: true });
    const key = (e: KeyboardEvent) => {
      // A window above this one has used the key already.
      if (e.defaultPrevented) return;
      if (e.key === "Escape") close();
      if (e.key !== "Tab") return;
      const list = [...box.querySelectorAll<HTMLElement>("button:not(:disabled), input, [tabindex='0']"), ...document.querySelectorAll<HTMLElement>(".toast button")];
      const [first, last] = [list[0], list[list.length - 1]];
      if (e.shiftKey && (document.activeElement === first || document.activeElement === box)) { last?.focus(); e.preventDefault(); }
      else if (!e.shiftKey && document.activeElement === last) { first?.focus(); e.preventDefault(); }
    };
    addEventListener("keydown", key);
    onCleanup(() => { removeEventListener("keydown", key); giveBack(); });
  });
  let from: number | null = null;
  const move = (e: PointerEvent) => { if (from !== null) box.style.transform = `translateY(${Math.max(0, e.clientY - from)}px)`; };
  const end = (e: PointerEvent) => {
    if (from === null) return;
    if (e.clientY - from > 90) close();
    else box.style.transform = "";
    from = null;
  };
  return (
    <div class="layer">
      <div class="scrim" onClick={close} />
      <div ref={box} class={`sheet glim-hue${props.steady ? " steady" : ""}${props.roomy ? " roomy" : ""}`} role="dialog" aria-modal="true" aria-label={props.title} tabIndex={-1}>
        <div class="sheet-head" onPointerDown={(e) => { if ((e.target as Element).closest("button")) return; from = e.clientY; e.currentTarget.setPointerCapture(e.pointerId); }} onPointerMove={move} onPointerUp={end} onPointerCancel={end}>
          <span class="handle" aria-hidden="true" />
          <Show when={props.back}><button type="button" class="icon" aria-label={t("Back")} onClick={() => props.back!()}><Glyph name="IconBack" size={18} /></button></Show>
          <h2>{props.title}<Show when={props.hint}>{(tip) => <Hint tip={tip()} />}</Show></h2>
        </div>
        <div ref={body} class="sheet-body">{props.children}</div>
        <Show when={!props.roomy}><div class="sheet-foot"><Show when={foot()} fallback={<Shut />}>{foot()}</Show></div></Show>
      </div>
    </div>
  );
}

/** On a strip that is swiped, a tap picks a point and only a held finger moves it. The slider below stays for the keyboard. Returns the class of the plot. */
export function useScrub(box: () => HTMLElement, count: () => number, onPick: (i: number) => void, last = () => count() - 1) {
  const strip = useInStrip();
  createEffect(() => {
    if (!strip()) return;
    const el = box();
    let timer = 0;
    let held = false;
    let start = { x: 0, y: 0 };
    const put = (x: number) => { const r = el.getBoundingClientRect(); onPick(Math.min(last(), Math.max(0, Math.round(((x - r.left) / r.width) * (count() - 1))))); };
    const down = (e: PointerEvent) => { if (e.pointerType === "mouse") return; start = { x: e.clientX, y: e.clientY }; clearTimeout(timer); timer = window.setTimeout(() => { held = true; put(start.x); }, 250); };
    const move = (e: TouchEvent) => {
      const t = e.touches[0];
      if (held) { e.preventDefault(); put(t.clientX); }
      else if (Math.hypot(t.clientX - start.x, t.clientY - start.y) > 8) clearTimeout(timer);
    };
    const up = () => { clearTimeout(timer); setTimeout(() => { held = false; }, 0); };
    const click = (e: MouseEvent) => { if (!held && e.detail) put(e.clientX); };
    el.addEventListener("pointerdown", down);
    el.addEventListener("touchmove", move, { passive: false });
    el.addEventListener("touchend", up);
    el.addEventListener("pointercancel", up);
    el.addEventListener("click", click);
    onCleanup(() => { clearTimeout(timer); el.removeEventListener("pointerdown", down); el.removeEventListener("touchmove", move); el.removeEventListener("touchend", up); el.removeEventListener("pointercancel", up); el.removeEventListener("click", click); });
  });
  return () => (strip() ? "plot swipes" : "plot");
}

export interface Point { v: number; label: string; say?: string }
/** A line over time with one point under the finger. What lies after `now` is a forecast and drawn dashed. */
export function Curve(props: { points: Point[]; now?: number; at: number; onPick: (i: number) => void; step?: boolean; label: string }) {
  let plot!: HTMLDivElement;
  const kind = useScrub(() => plot, () => props.points.length, (i) => props.onPick(i));
  const W = 1000;
  const H = 200;
  const ends = createMemo(() => {
    const values = props.points.map((p) => p.v);
    const [low, top] = [Math.min(...values), Math.max(...values)];
    const zero = props.step || props.now === 0;
    return { low: zero ? Math.min(0, low) : low - Math.abs(low) * 0.06, top: zero ? Math.max(0, top) * 1.04 : top + Math.abs(top) * 0.04 };
  });
  const steps = () => Math.max(1, props.points.length - 1);
  const x = (i: number) => (i / steps()) * W;
  const y = (v: number) => H - ((v - ends().low) / (ends().top - ends().low || 1)) * H;
  const line = (a: number, b: number) => props.points.slice(a, b + 1).map((p, i) => (i === 0 ? `M${x(a)} ${y(p.v)}` : props.step ? `H${x(a + i)}V${y(p.v)}` : `L${x(a + i)} ${y(p.v)}`)).join("");
  const last = () => props.now ?? props.points.length - 1;
  const at = () => Math.min(props.at, props.points.length - 1);
  return (
    <div class="curve glim-hue">
      <div ref={plot} class={kind()}>
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden="true">
          <path class="area" d={`${line(0, last())}V${H}H0Z`} />
          <path class="line" d={line(0, last())} />
          <Show when={last() < props.points.length - 1}><path class={last() ? "ahead" : "ahead own"} d={line(last(), props.points.length - 1)} /></Show>
        </svg>
        <Show when={ends().low < 0}><span class="limitline" style={{ top: `${(y(0) / H) * 100}%` }} aria-hidden="true"><b>{t("{sign}0", { sign: currencySign() })}</b></span></Show>
        <span class="cursor" style={{ "inset-inline-start": `${(at() / steps()) * 100}%` }} aria-hidden="true"><i style={{ top: `${(y(props.points[at()].v) / H) * 100}%` }} /></span>
        <input type="range" min={0} max={props.points.length - 1} value={at()} aria-label={props.label} aria-valuetext={props.points[at()].say ?? props.points[at()].label} onInput={(e) => props.onPick(Number(e.currentTarget.value))} />
      </div>
      <div class="ends" aria-hidden="true"><span>{props.points[0].label}</span><span>{props.points[props.points.length - 1].label}</span></div>
    </div>
  );
}

const DIGIT = /\d/;
/** What a digit passes on its way: a whole turn when the figure appears, the shorter way round when it changes. */
function runOf(from: number | null, to: number, place: number) {
  if (from === null) return { list: Array.from({ length: 6 + place * 2 }, (_, i) => (to + 100 - (6 + place * 2) + i) % 10), down: false };
  const up = (to - from + 10) % 10;
  return up <= 5 ? { list: Array.from({ length: up }, (_, i) => (from + i) % 10), down: false } : { list: Array.from({ length: 10 - up }, (_, i) => (to + i + 1) % 10), down: true };
}
interface Char { key: string; ch: string; run?: { list: number[]; down: boolean; soft: boolean; place: number } }
/** A figure whose digits roll into place. `bare` leaves out the copy for screen readers where the button around it is named. */
export function Rolling(props: { value: number; format: (n: number) => string; bare?: boolean }) {
  const text = createMemo(() => props.format(props.value));
  // A character that stays where it is keeps its place on the page and does not roll again.
  const shown = createMemo<{ was: string; list: Char[] }>((before) => {
    const { was } = before;
    const known = new Map(before.list.map((c) => [c.key, c]));
    const chars = [...text()];
    let digit = 0;
    const list = chars.map((ch, i): Char => {
      const right = chars.length - 1 - i;
      const key = `${right}${ch}`;
      if (!DIGIT.test(ch)) return known.get(key) ?? { key, ch };
      const old = was[was.length - 1 - right];
      const run = { ...runOf(was ? (DIGIT.test(old ?? "") ? Number(old) : 0) : null, Number(ch), digit++), soft: !!was, place: digit };
      return known.get(key) ?? { key, ch, run };
    });
    return { was: text(), list };
  }, { was: "", list: [] });
  return (
    <>
      <span class="odo" aria-hidden="true">
        <For each={shown().list}>
          {({ ch, run }) => (run ? <b><i data-run={run.list.length ? run.list.join("\n") : undefined} data-down={run.down ? "" : undefined} data-soft={run.soft ? "" : undefined} style={{ "--n": run.down ? -run.list.length : run.list.length, "--p": run.place }}>{ch}</i></b> : <span>{ch}</span>)}
        </For>
      </span>
      <Show when={!props.bare}><span class="glim-sr-only">{text()}</span></Show>
    </>
  );
}

export interface MonthSteps { name: string; back?: () => void; next?: () => void }
/** With `months` the label turns from month to month by itself. Whether it can be pressed is settled when it is drawn. */
export function Hero(props: { label: JSX.Element; value: number; format: (n: number) => string; children?: JSX.Element; onClick?: () => void; tip?: string; months?: MonthSteps }) {
  const turn = (name: string, glyph: string, run: () => (() => void) | undefined) => <button type="button" class="icon" aria-label={name} title={name} disabled={!run()} onClick={() => run()?.()}><Glyph name={glyph} size={18} /></button>;
  const label = () => <span class="hero-label">{props.label}</span>;
  const inner = () => (
    <>
      <Show when={!!props.months} fallback={label()}>
        <span class="hero-months">{turn(t("Previous month"), "IconBack", () => props.months?.back)}{label()}{turn(t("Next month"), "IconForward", () => props.months?.next)}<span class="glim-sr-only" aria-live="polite">{props.months?.name}</span></span>
      </Show>
      <span class="hero-figure glim-num"><Rolling value={props.value} format={props.format} /></span>
      {props.children}
    </>
  );
  if (untrack(() => props.onClick)) return <button type="button" class="hero glim-hue" aria-label={props.tip} onClick={() => props.onClick!()}>{inner()}</button>;
  return <section class="hero glim-hue">{inner()}</section>;
}

export const Typing = () => <span class="typing" role="status" aria-label={t("Thinking")}><i /><i /><i /></span>;
export const saveFoot = (label: string, onSave: () => void, disabled: Accessor<boolean> = () => false, glyph = "IconSave") => (
  <>
    <Action label={t("Cancel")} glyph="IconClose" onClick={close} />
    <Action label={label} glyph={glyph} main disabled={disabled()} onClick={onSave} />
  </>
);
export const accountName = (id: string) => named(state.accounts.find((a) => a.id === id)?.name ?? "");
