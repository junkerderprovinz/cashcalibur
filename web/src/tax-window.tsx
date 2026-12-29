import { For, Show, createMemo, createSignal } from "solid-js";
import { download } from "./backups.tsx";
import { useBusy } from "./busy.ts";
import { count, money, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { close, kindOf, showBookings } from "./store.ts";
import { gathered, taxYears, usualYear, type Gathered } from "./tax.ts";
import { Action, CategoryTile, Row, SheetFrame } from "./ui.tsx";

const receipts = (n: number) => (n === 1 ? "1 Beleg" : `${n || "keine"} Belege`);

export function TaxWindow() {
  const [year, setYear] = createSignal(usualYear());
  const list = createMemo(() => gathered(year()));
  const { busy, run } = useBusy();
  const at = () => taxYears().indexOf(year());
  const turn = (by: number, name: string, glyph: string) => <button type="button" class="icon" aria-label={name} title={name} disabled={!taxYears()[at() + by]} onClick={() => setYear(taxYears()[at() + by])}><Glyph name={glyph} size={18} /></button>;
  const show = (g: Gathered) => {
    close();
    showBookings({ category: g.category ?? "Ohne Kategorie", tax: true, range: { kind: "own", from: `${year()}-01-01`, to: `${year()}-12-31` } });
  };
  return (
    <SheetFrame steady title="Für die Steuer" hint={list().length ? "In der Mappe liegen die Liste, die Summen und alle angehängten Belege." : undefined} foot={<><Action label="Schließen" glyph="IconClose" onClick={close} /><Action label="Herunterladen" glyph="IconDownload" main disabled={busy() || !list().length} onClick={() => void run(() => download(`tax.zip?year=${year()}`, `Die Mappe für ${year()}`))} /></>}>
      <div class="stack">
        <div class="monthstep">{turn(-1, "Voriges Jahr", "IconBack")}<b aria-live="polite">{year()}</b>{turn(1, "Nächstes Jahr", "IconForward")}</div>
        <Show when={list().length} fallback={<p class="said">Für {year()} ist noch nichts dabei. Schalte bei einer Kategorie oder einer Buchung „Für die Steuer“ ein, dann sammle ich sie hier.</p>}>
          <div class="rows"><For each={list()}>{(g) => <Row name={g.category ?? "Ohne Kategorie"} sub={`${count(g.count)}, ${receipts(g.receipts)}`} tile={<CategoryTile name={g.category} />} value={kindOf(g.category) === "in" ? signed(g.sum) : money(-g.sum)} onClick={() => show(g)} />}</For></div>
        </Show>
      </div>
    </SheetFrame>
  );
}
