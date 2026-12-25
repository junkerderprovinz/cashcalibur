import { For, Show, createEffect, createMemo, onCleanup } from "solid-js";
import { moveItem, reorderList } from "@glimstone/core";
import { Glyph } from "./glyph.tsx";
import { CARDS, MORE_CARDS, state, type CardId } from "./state.ts";
import { close, prefer } from "./store.ts";
import { Action, SheetFrame, useWidth } from "./ui.tsx";

export const CARD_NAMES: Record<CardId, string> = { vermoegen: "Mein Vermögen", ki: "Deine KI", grenzen: "Ausgabelimits", offen: "Wartet auf dich", kommt: "Kommt bis zum Gehalt", ziele: "Sparziele", kredite: "Kredite", jahr: "Dein Jahr", monat: "Dieser Monat", wofuer: "Ausgaben im Monat", zuletzt: "Letzte Buchungen", kasse: "Gemeinsame Kasse", fristen: "Kündigungsfristen", projekte: "Sammlungen", dividenden: "Dividenden" };
const GLYPHS: Record<CardId, string> = { vermoegen: "IconWallet", ki: "IconKi", grenzen: "IconPie", offen: "IconNotifications", kommt: "IconCalendar", ziele: "IconStar", kredite: "IconHourglass", jahr: "IconWhatsNew", monat: "IconTrend", wofuer: "IconPie", zuletzt: "IconViewList", kasse: "IconAccounts", fristen: "IconClock", projekte: "IconFolder", dividenden: "IconCoins" };

/** Lets the children of a column change places. `shown` are the ones on the page, since a card can be switched off or have nothing to say. */
export function useReorder(box: () => HTMLElement, shown: () => CardId[], on: () => boolean = () => true) {
  createEffect(() => {
    if (!on()) return;
    const el = box();
    const place = (from: number, to: number) => moveItem(state.cards, state.cards.indexOf(shown()[from]), state.cards.indexOf(shown()[to]));
    onCleanup(reorderList(el, {
      hold: true,
      items: () => [...el.children] as HTMLElement[],
      onMove: (from, to) => void prefer({ cards: place(from, to) }),
      moved: (from, to, count) => `${CARD_NAMES[shown()[from]]}, Platz ${to + 1} von ${count}`,
    }));
  });
}

/** Order and choice of the overview's cards in one place, for those who would never think of holding one. */
export function CardsWindow() {
  let box!: HTMLDivElement;
  const width = useWidth();
  const list = createMemo(() => state.cards.filter((c) => (c !== "ki" || state.ki.on) && (c !== "kasse" || !!state.pot)));
  useReorder(() => box, list);
  const changed = () => state.hidden.length !== MORE_CARDS.length || state.hidden.some((c) => !MORE_CARDS.includes(c)) || state.cards.some((c, i) => c !== CARDS[i]);
  const toggle = (c: CardId) => prefer({ hidden: state.hidden.includes(c) ? state.hidden.filter((x) => x !== c) : [...state.hidden, c] });
  return (
    <SheetFrame steady title="Karten anpassen" foot={<><Show when={changed()}><Action label="Wie am Anfang" glyph="IconUndo" onClick={() => prefer({ cards: CARDS, hidden: MORE_CARDS })} /></Show><Action label="Fertig" glyph="IconCheck" main onClick={close} /></>}>
      <p class="said">Halt eine Karte fest und zieh sie an ihren Platz.{width() === "phone" && " Das geht auch direkt auf der Übersicht."} Weiter unten warten noch mehr Karten.</p>
      <div ref={box} class="sortlist">
        <For each={list()}>
          {(c) => (
            <button type="button" role="switch" aria-checked={!state.hidden.includes(c)} aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown" class="sortrow" onClick={() => toggle(c)}>
              <span class="grip" aria-hidden="true"><Glyph name="IconGrip" size={16} /></span>
              <Glyph name={GLYPHS[c]} size={20} />
              <span class="nm">{CARD_NAMES[c]}</span>
              <span class="sw" aria-hidden="true"><i /></span>
            </button>
          )}
        </For>
      </div>
    </SheetFrame>
  );
}
