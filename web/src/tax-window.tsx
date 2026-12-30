import { For, Show, createMemo, createSignal } from "solid-js";
import { download } from "./backups.tsx";
import { useBusy } from "./busy.ts";
import { count, money, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { named, plural, t } from "./i18n.ts";
import { close, kindOf, showBookings } from "./store.ts";
import { gathered, taxYears, usualYear, type Gathered } from "./tax.ts";
import { Action, CategoryTile, Row, SheetFrame } from "./ui.tsx";

const receipts = (n: number) => (n ? plural(n, "1 receipt", "{n} receipts") : t("no receipts"));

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
    <SheetFrame steady title={t("For your tax return")} hint={list().length ? t("The folder holds the list, the totals and all attached receipts.") : undefined} foot={<><Action label={t("Close")} glyph="IconClose" onClick={close} /><Action label={t("Download")} glyph="IconDownload" main disabled={busy() || !list().length} onClick={() => void run(() => download(`tax.zip?year=${year()}`, t("The folder for {year}", { year: year() })))} /></>}>
      <div class="stack">
        <div class="monthstep">{turn(-1, t("Previous year"), "IconBack")}<b aria-live="polite">{year()}</b>{turn(1, t("Next year"), "IconForward")}</div>
        <Show when={list().length} fallback={<p class="said">{t("There is nothing for {year} yet. Switch on “For your tax return” for a category or a transaction, and I will gather it here.", { year: year() })}</p>}>
          <div class="rows"><For each={list()}>{(g) => <Row name={named(g.category ?? "Ohne Kategorie")} sub={`${count(g.count)}, ${receipts(g.receipts)}`} tile={<CategoryTile name={g.category} />} value={kindOf(g.category) === "in" ? signed(g.sum) : money(-g.sum)} onClick={() => show(g)} />}</For></div>
        </Show>
      </div>
    </SheetFrame>
  );
}
