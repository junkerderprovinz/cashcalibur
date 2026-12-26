import { createSignal } from "solid-js";
import type { Figures, Look, Recipe } from "./figure.ts";

const LONGEST = 50;
/** The figure somebody is putting together, with the way back. */
export function lookHistory(figure: Figures, from?: Recipe) {
  const [look, setLook] = createSignal(figure.start(from));
  const [past, setPast] = createSignal<Look[]>([]);
  const go = (next: Look) => {
    if (JSON.stringify(next) === JSON.stringify(look())) return;
    setPast([...past(), look()].slice(-LONGEST));
    setLook(next);
  };
  return {
    look,
    set: (key: string, value: string) => go(figure.change(look(), key, value)),
    roll: () => go(figure.roll(look())),
    undo: () => { const last = past().at(-1); if (last) { setPast(past().slice(0, -1)); setLook(last); } },
    canUndo: () => past().length > 0,
  };
}
