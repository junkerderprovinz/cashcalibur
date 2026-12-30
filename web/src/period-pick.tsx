import { Show, createSignal, onCleanup, untrack } from "solid-js";
import { NumberField } from "@glimstone/solid";
import { Select } from "@glimstone/solid/Select";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";

type Unit = "d" | "w" | "m";
const UNITS: Record<Unit, [name: string, most: number]> = { d: [t("Days"), 180], w: [t("Weeks"), 52], m: [t("Months"), 60] };
const OWN = "own";
const PAUSE = 600;

/** The usual periods, and one more entry for a number of the user's own. A period is written as in "6w". With `later` a typed number counts after a pause, for a window that saves by itself. */
export function PeriodPick(props: { label: string; list: [period: string, label: string][]; value: string; units: Unit[]; glyph?: string; later?: boolean; onChange: (period: string, own: boolean) => void }) {
  const [own, setOwn] = createSignal(untrack(() => !props.list.some(([period]) => period === props.value)));
  const [text, setText] = createSignal<string | null>(null);
  const unit = () => props.units.find((u) => props.value.endsWith(u)) ?? props.units[0];
  let timer = 0;
  let waiting: string | null = null;
  const flush = () => {
    clearTimeout(timer);
    if (waiting) props.onChange(waiting, true);
    waiting = null;
  };
  onCleanup(flush);
  const put = (n: number, u: Unit) => `${Math.min(n, UNITS[u][1])}${u}`;
  const type = (field: HTMLInputElement) => {
    const n = Math.floor(Number(field.value));
    if (n > UNITS[unit()][1]) field.value = String(UNITS[unit()][1]);
    setText(field.value);
    clearTimeout(timer);
    waiting = n > 0 ? put(n, unit()) : null;
    if (props.later) timer = window.setTimeout(flush, PAUSE);
    else flush();
  };
  const pick = (period: string) => {
    setOwn(period === OWN);
    if (period !== OWN) props.onChange(period, false);
    else props.onChange(put(parseInt(props.value) || 1, unit()), true);
  };
  const change = (to: string) => { waiting = null; props.onChange(put(parseInt(text() || props.value) || 1, to as Unit), true); };
  const options = () => [...props.list, [OWN, t("Your own choice")]].map(([value, label]) => ({ value, label, glyph: () => <Glyph name={value === OWN ? "IconPencil" : (props.glyph ?? "IconCalendar")} size={16} /> }));
  return (
    <>
      <Select label={props.label} hideLabel width="fill" options={options()} value={own() ? OWN : props.value} onChange={pick} />
      <Show when={own()}>
        <div class="ownpick">
          <NumberField aria-label={t("{name}, number", { name: props.label })} min={1} max={UNITS[unit()][1]} inputMode="numeric" unit={props.units.length > 1 ? undefined : UNITS[unit()][0]} value={text() ?? parseInt(props.value)} onChange={(e) => type(e.currentTarget)} onBlur={() => { flush(); setText(null); }} />
          <Show when={props.units.length > 1}><Select label={t("{name}, unit", { name: props.label })} hideLabel width="fill" options={props.units.map((u) => ({ value: u, label: UNITS[u][0] }))} value={unit()} onChange={change} /></Show>
        </div>
      </Show>
    </>
  );
}
