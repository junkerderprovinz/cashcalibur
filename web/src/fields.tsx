import { For, Show, children, createSignal, onMount, type JSX } from "solid-js";
import { thisMonth } from "./calendar.ts";
import type { Art } from "./data.ts";
import { currencyName, currencySign, monthName, monthShort, plainAmount } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";
import { Picture, Tile } from "./ui.tsx";

/** The name of a field stands in it. Once something is typed it moves to the end, so a filled one still says what it is. `clean` drops what does not belong into the field while it is typed. */
export function Field(props: { label: string; value: string; onChange: (v: string) => void; onBlur?: () => void; glyph?: string; hint?: string; secret?: boolean; number?: boolean; focus?: boolean; clean?: (v: string) => string }) {
  let input!: HTMLInputElement;
  const type = () => {
    const value = props.clean ? props.clean(input.value) : input.value;
    if (value !== input.value) input.value = value;
    props.onChange(value);
  };
  onMount(() => { if (props.focus) input.focus({ preventScroll: true }); });
  return (
    <label class="field">
      <Show when={props.glyph}>{(glyph) => <Glyph name={glyph()} size={18} />}</Show>
      <input ref={input} aria-label={props.label} type={props.secret ? "password" : "text"} autocomplete="off" inputMode={props.number ? "decimal" : undefined} placeholder={props.hint ?? props.label} value={props.value} onInput={type} onBlur={() => props.onBlur?.()} />
      <Show when={props.value}><span class="tail" aria-hidden="true">{props.label}</span></Show>
    </label>
  );
}
/** A row whose value is typed right where the others show theirs. */
export const WriteRow = (props: { label: string; glyph: string; hint: string; value: string; onChange: (v: string) => void }) => (
  <label class="row write">
    <Tile glyph={props.glyph} />
    <span class="tx"><span class="nm">{props.label}</span></span>
    <input class="val" aria-label={props.label} autocomplete="off" placeholder={props.hint} value={props.value} onInput={(e) => props.onChange(e.currentTarget.value)} />
    <span class="chev" aria-hidden="true"><Glyph name="IconPencil" size={14} /></span>
  </label>
);
export const SymbolButton = (props: { art: Art; tile?: JSX.Element; onClick: () => void }) => <button type="button" class="artpick" onClick={() => props.onClick()}>{props.tile ?? <Picture art={props.art} />}<span>{t("Change the picture")}</span></button>;
/** Keeps what belongs to an amount. An overdrawn account starts with a minus. */
export const euroInput = (v: string) => v.replace("\u2212", "-").replace(/[^\d.,-]/g, "").replace(/(?!^)-/g, "");
export const amountOnly = (v: string) => euroInput(v).replace("-", "");

export function AmountInput(props: { label: string; value: string; onChange: (v: string) => void; placeholder?: string; focus?: boolean }) {
  let input!: HTMLInputElement;
  const hint = () => props.placeholder ?? plainAmount(0);
  onMount(() => { if (props.focus) input.focus({ preventScroll: true }); });
  const type = () => { input.value = amountOnly(input.value); props.onChange(input.value); };
  return <label class="amount"><input ref={input} autocomplete="off" inputMode="decimal" aria-label={`${props.label} in ${currencyName()}`} placeholder={hint()} style={{ width: `${Math.max(hint().length, props.value.length) + 0.3}ch` }} value={props.value} onInput={type} /><span aria-hidden="true">{currencySign()}</span></label>;
}

export interface Option { id: string; name: string; sub: JSX.Element; end?: JSX.Element }
/** Two or three ways to go on, each with what it leads to. */
export function Options(props: { label: string; items: Option[]; value: string; onChange: (id: string) => void }) {
  return (
    <div class="options" role="radiogroup" aria-label={props.label}>
      <For each={props.items}>
        {(o) => {
          const end = children(() => o.end);
          return (
            <button type="button" role="radio" aria-checked={o.id === props.value} onClick={() => props.onChange(o.id)}>
              <i aria-hidden="true" /><span class="tx"><b>{o.name}</b><span class="sb">{o.sub}</span></span><Show when={end()}><span class="val">{end()}</span></Show>
            </button>
          );
        }}
      </For>
    </div>
  );
}

const FIRST = 2005;
const TWELVE = Array.from({ length: 12 }, (_, i) => String(i + 1).padStart(2, "0"));
export function MonthPick(props: { value: string; onPick: (month: string) => void; first?: string; last?: string }) {
  const [y, setY] = createSignal(Number(props.value.slice(0, 4)));
  const first = () => props.first ?? `${FIRST}-01`;
  const last = () => props.last ?? thisMonth();
  const turn = (by: number, name: string, glyph: string, off: () => boolean) => <button type="button" class="icon" aria-label={name} title={name} disabled={off()} onClick={() => setY(y() + by)}><Glyph name={glyph} size={18} /></button>;
  return (
    <section class="labelled">
      <div class="monthstep">{turn(-1, t("Previous year"), "IconBack", () => y() <= Number(first().slice(0, 4)))}<b aria-live="polite">{y()}</b>{turn(1, t("Next year"), "IconForward", () => y() >= Number(last().slice(0, 4)))}</div>
      <div class="monthpick">
        <For each={TWELVE}>{(m) => <button type="button" aria-label={`${monthName(`${thisMonth().slice(0, 4)}-${m}`)} ${y()}`} aria-pressed={props.value === `${y()}-${m}`} disabled={`${y()}-${m}` < first() || `${y()}-${m}` > last()} onClick={() => props.onPick(`${y()}-${m}`)}>{monthShort(`${y()}-${m}`)}</button>}</For>
      </div>
    </section>
  );
}
