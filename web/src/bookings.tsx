import { For, Show, createEffect, createMemo, createSignal, on } from "solid-js";
import { EmptyState } from "@glimstone/solid";
import { AccountChip } from "./accounts.tsx";
import { BookingBody } from "./booking-windows.tsx";
import { today } from "./calendar.ts";
import { total } from "./data.ts";
import { drag } from "./drag.ts";
import { money, monthName, relativeDay, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { tap } from "./hints.ts";
import { named, t } from "./i18n.ts";
import { usePane } from "./pane.ts";
import { nameOf } from "./periods.ts";
import { set, state, type Filter } from "./state.ts";
import { active, bookingOf, kindOf, listed, nameOfBooking, open, spending, suggested } from "./store.ts";
import { Action, BookingRow, Tile, useWidth, type FrameParts } from "./ui.tsx";

const PAGE = 40;
/** The same steps as in a window, inside the pane beside a list. */
function PaneFrame(props: { title: string; parts: FrameParts }) {
  let pane!: HTMLElement;
  createEffect(on(() => props.parts.at, () => { pane.scrollTop = 0; }, { defer: true }));
  return (
    <aside ref={pane} class="pane glim-hue">
      <div class="pane-head"><Show when={props.parts.back}><button type="button" class="icon" aria-label={t("Back")} title={t("Back")} onClick={() => props.parts.back!()}><Glyph name="IconBack" size={18} /></button></Show><h2>{props.title}</h2></div>
      {props.parts.body}
      <Show when={props.parts.foot}><div class="acts">{props.parts.foot}</div></Show>
    </aside>
  );
}

export function Bookings() {
  let strip!: HTMLDivElement;
  const width = useWidth();
  const wide = () => width() !== "phone";
  const [count, setCount] = createSignal(PAGE);
  drag(() => strip, "x");
  const list = createMemo(() => state.bookings.filter(listed));
  const days = createMemo(() => Map.groupBy(list().slice(0, count()), (b) => b.day));
  const months = createMemo(() => Map.groupBy(list(), (b) => b.day.slice(0, 7)));
  const heads = createMemo(() => { const known = new Set<string>(); return new Set([...days().keys()].filter((d) => !known.has(d.slice(0, 7)) && known.add(d.slice(0, 7)))); });
  const shelved = () => state.accounts.filter((a) => a.archived);
  // Coins are not booked, so their accounts would have nothing to switch.
  const choice = () => [...active(), ...(state.archive ? shelved() : [])].filter((a) => !a.coins);
  const flip = (id: string) => set({ off: state.off.includes(id) ? state.off.filter((x) => x !== id) : [...state.off, id] });
  const chips = (): [keyof Filter, string][] => {
    const { category, sub, month, range, guarantee, tax } = state.filter;
    return [...(category ? [["category", named(category)]] : []), ...(sub ? [["sub", named(sub)]] : []), ...(month ? [["month", monthName(month)]] : []), ...(range ? [["range", nameOf(range)]] : []), ...(guarantee ? [["guarantee", t("With a warranty")]] : []), ...(tax ? [["tax", t("For your tax return")]] : [])] as [keyof Filter, string][];
  };
  /** The same figure the page of a category shows, where only the sending side of a transfer counts. */
  const monthSum = (month: string) => {
    const all = months().get(month) ?? [];
    const kind = state.filter.category && kindOf(state.filter.category);
    return kind ? signed(total(kind === "move" ? all.filter((b) => b.amount < 0) : all)) : money(-total(spending(all)) || 0);
  };
  const { current, pick } = usePane(list);
  const filtered = () => Object.values(state.filter).some(Boolean);
  const none = () => (!choice().length && shelved().length ? t("Your transactions are in the archive.") : choice().every((a) => state.off.includes(a.id)) ? t("{tap} an account above.", { tap: tap() }) : state.find.trim() ? t("Nothing found for “{text}”.", { text: state.find.trim() }) : filtered() ? t("No transaction fits this filter.") : t("There are no transactions here yet."));
  return (
    <div class={wide() ? "panes" : undefined}>
      <div class="glim-hue">
        <div ref={strip} class="which" role="group" aria-label={t("Accounts")}>
          <For each={choice()}>{(a) => <AccountChip a={a} on={!state.off.includes(a.id)} onClick={() => flip(a.id)} />}</For>
          <Show when={shelved().length}><button type="button" class="more" aria-expanded={state.archive} onClick={() => set({ archive: !state.archive, off: state.off.filter((id) => !shelved().some((a) => a.id === id)) })}><Tile art="z-kiste" /><span>{state.archive ? t("Hide") : t("Archive")}</span></button></Show>
        </div>
        <div class="search">
          <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={t("Search transactions")} placeholder={t("Name, note or amount")} value={state.find} onInput={(e) => set({ find: e.currentTarget.value })} /></label>
          <button type="button" class="icon boxed" aria-label={t("Filter")} title={t("Filter")} onClick={() => open({ kind: "filter" })}><Glyph name="IconFilter" size={18} /></button>
        </div>
        <Show when={chips().length}><div class="chips"><For each={chips()}>{([key, name]) => <button type="button" class="chip" aria-label={t("Remove the filter {name}", { name })} onClick={() => set({ filter: { ...state.filter, [key]: undefined, ...(key === "category" && { sub: undefined }) } })}>{name}<Glyph name="IconClose" size={12} /></button>}</For></div></Show>
        <Show when={state.filter.category === "Ohne Kategorie" && suggested().length}><div class="suggests"><Action label={t("Show suggestions from your AI")} glyph="IconKi" main wide onClick={() => open({ kind: "suggested" })} /></div></Show>
        <For each={[...days().keys()]}>
          {(day) => (
            <section>
              <Show when={heads().has(day) && !state.find.trim()}><h2 class="month"><span>{monthName(day.slice(0, 7))}</span><span class="glim-num">{monthSum(day.slice(0, 7))}</span></h2></Show>
              <h3 class="day">{relativeDay(day, today())}</h3>
              <div class="rows"><For each={days().get(day)}>{(b) => <BookingRow b={b} pickable picked={wide() && !state.picked.length && b.id === current()?.id} onOpen={wide() ? () => pick(b.id) : undefined} />}</For></div>
            </section>
          )}
        </For>
        <Show when={!list().length}><Show when={state.bookings.length} fallback={<EmptyState art="empty" title={t("There are no transactions here yet.")} />}><p class="nothing">{none()}</p></Show></Show>
        <Show when={list().length > count()}><Action label={t("Show older ones")} glyph="IconMoveDown" wide onClick={() => setCount(count() + PAGE)} /></Show>
      </div>
      <Show when={wide() && current()?.id} keyed>
        {(id) => <BookingBody id={id} frame={(p) => <PaneFrame title={p().title ?? nameOfBooking(bookingOf(id) ?? { name: "" })} parts={p()} />} />}
      </Show>
    </div>
  );
}
