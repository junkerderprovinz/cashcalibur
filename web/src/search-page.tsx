import { For, Show, createEffect, createMemo, createSignal, on, onMount, type JSX } from "solid-js";
import { AccountTile } from "./bank-tile.tsx";
import { today } from "./calendar.ts";
import { toCategory } from "./charts.tsx";
import { euros, money, shortDay, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { inside } from "./goal-end.ts";
import { guaranteeSaid } from "./guarantee.ts";
import { locale, named, t } from "./i18n.ts";
import { monthRange } from "./periods.ts";
import { found, withLatest, type Setting } from "./search.ts";
import { settingGlyph, settingName } from "./settings.tsx";
import { set, state } from "./state.ts";
import { nameOfBooking, open, prefer, showBookings, spentOn, worthOf } from "./store.ts";
import { BookingTile, CategoryTile, Row, Tile, go } from "./ui.tsx";

const FIRST = 3;

/** Takes the place of the heading. Coming back to a word leaves the keyboard of a phone closed. */
export function SearchHead() {
  let box!: HTMLInputElement;
  onMount(() => { if (!state.seek) box.focus({ preventScroll: true }); });
  return (
    <label class="field headfind">
      <Glyph name="IconSearch" size={18} />
      <input ref={box} type="search" enterkeyhint="search" aria-label={t("Search everything")} placeholder={t("What are you looking for?")} value={state.seek} onInput={(e) => set({ seek: e.currentTarget.value })} onKeyDown={(e) => { if (e.key === "Enter") box.blur(); }} />
      <Show when={state.seek}><button type="button" class="icon" aria-label={t("Clear the search")} title={t("Clear the search")} onClick={() => { set({ seek: "" }); box.focus(); }}><Glyph name="IconClose" size={16} /></button></Show>
    </label>
  );
}

function Hits<T>(props: { name: string; items: T[]; first?: number; all?: () => void; row: (t: T) => JSX.Element }) {
  const [more, setMore] = createSignal(false);
  const first = () => props.first ?? FIRST;
  createEffect(on(() => state.seek, () => setMore(false), { defer: true }));
  return (
    <Show when={props.items.length}>
      <section>
        <h2 class="month"><span>{props.name}</span><Show when={props.items.length > first() && !more()}><button type="button" class="aside" onClick={() => (props.all ? props.all() : setMore(true))}>{t("All {n}", { n: props.items.length.toLocaleString(locale) })}<Glyph name={props.all ? "IconForward" : "IconMoveDown"} size={12} /></button></Show></h2>
        <div class="rows"><For each={more() ? props.items : props.items.slice(0, first())}>{props.row}</For></div>
      </section>
    </Show>
  );
}

/** Opens a page of the settings where its card with this heading begins. Some cards are drawn only once the server has answered. */
function toSetting({ page, card }: Setting) {
  let tries = 60;
  const show = () => {
    const heading = [...document.querySelectorAll(".view .glim-panel-heading")].find((h) => h.textContent === card);
    if (heading) heading.closest(".glim-panel")!.scrollIntoView({ block: "start" });
    else if (tries--) requestAnimationFrame(show);
  };
  if (card) addEventListener("hashchange", () => requestAnimationFrame(show), { once: true });
  go(`einstellungen/${page}`);
}

export function SearchPage() {
  const hits = createMemo(() => found(state.seek));
  const none = () => !!state.seek.trim() && Object.values(hits()).every((list) => !list.length);
  /** A word counts as looked for once it has led somewhere. */
  const then = (run: () => void) => () => {
    const words = withLatest(state.searched, state.seek);
    if (words.join("\n") !== state.searched.join("\n")) void prefer({ searched: words });
    run();
  };
  const allBookings = () => {
    set({ filter: {}, find: state.seek.trim(), off: [], archive: state.accounts.some((a) => a.archived) });
    go("buchungen");
  };
  return (
    <div class="finder glim-hue">
      <Show when={!state.seek.trim()}>
        <Show when={state.searched.length} fallback={<p class="nothing">{t("Search for transactions, contracts, amounts or settings.")}</p>}>
          <h2 class="month"><span>{t("Recent searches")}</span><button type="button" class="aside" onClick={() => void prefer({ searched: [] })}>{t("Clear")}</button></h2>
          <div class="rows"><For each={state.searched}>{(word) => <Row name={word} tile={<Tile glyph="IconSearch" />} onClick={() => set({ seek: word })} />}</For></div>
        </Show>
      </Show>
      <Hits name={t("Accounts")} items={hits().accounts} row={(a) => <Row name={named(a.name)} sub={a.archived ? t("Archived") : (a.bank ? named(a.bank) : t("Kept by hand"))} tile={<AccountTile a={a} />} value={money(worthOf(a))} onClick={then(() => go(`konto/${a.id}`))} />} />
      <Hits name={t("Contracts")} items={hits().contracts} row={(c) => <Row name={c.name} sub={named(c.sub ?? c.category ?? "") || undefined} tile={<CategoryTile name={c.category} sub={c.sub} />} value={money(c.amount)} onClick={then(() => open({ kind: "contract", id: c.name }))} />} />
      <Hits name={t("Loans")} items={hits().loans} row={(l) => <Row name={l.name} sub={t("{amount} a month", { amount: money(l.pay) })} tile={<Tile art={l.art} />} onClick={then(() => open({ kind: "loan", id: l.id }))} />} />
      <Hits name={t("Savings goals")} items={hits().goals} row={(g) => <Row name={g.name} sub={t("of {amount}", { amount: euros(g.target) })} tile={<Tile art={g.art} />} value={euros(inside(g))} onClick={then(() => open({ kind: "goal", id: g.id }))} />} />
      <Hits name={t("Collections")} items={hits().projects} row={(p) => <Row name={p.name} tile={<Tile art={p.art} />} onClick={then(() => go(`projekte/${p.id}`))} />} />
      <Hits name={t("Categories")} items={hits().categories} row={({ c, sub, name }) => <Row name={name} sub={sub && named(c.name)} tile={<CategoryTile name={c.name} sub={sub} />} value={c.kind ? undefined : money(spentOn(c.name, today().slice(0, 7), sub))} under={c.kind ? undefined : t("this month")} onClick={then(() => toCategory(c.name, monthRange(today().slice(0, 7))))} />} />
      <Hits name={t("Settings")} items={hits().settings} row={(s) => <Row name={s.name} sub={settingName(s.page)} tile={<Tile glyph={settingGlyph(s.page)} />} onClick={then(() => toSetting(s))} />} />
      <Hits name={t("Receipts with a warranty")} items={hits().receipts} all={then(() => showBookings({ guarantee: true }))} row={(b) => <Row name={nameOfBooking(b)} sub={guaranteeSaid(b.guarantee!)} tile={<BookingTile b={b} />} value={signed(b.amount)} onClick={then(() => open({ kind: "booking", id: b.id }))} />} />
      <Hits name={t("Transactions")} items={hits().bookings} first={5} all={then(allBookings)} row={(b) => <Row name={nameOfBooking(b)} sub={`${shortDay(b.day)}, ${b.sub || b.category ? named(b.sub ?? b.category!) : b.fix ? t("Balance adjusted") : t("without a category")}`} tile={b.fix ? <Tile art="a-waage" /> : <BookingTile b={b} />} value={signed(b.amount)} onClick={then(() => open({ kind: "booking", id: b.id }))} />} />
      <Show when={none()}><p class="nothing">{t("Nothing found for “{text}”.", { text: state.seek.trim() })}</p></Show>
    </div>
  );
}
