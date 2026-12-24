import { stage, still as calm } from "./motion.ts";
import { go } from "./ui.tsx";

const NAME = "konto";
const still = () => calm() || !document.startViewTransition;
/** Waits for the page the address leads to. Frames stand still while a transition is being prepared, so this asks by timer. */
const until = (find: () => HTMLElement | null) =>
  new Promise<HTMLElement | null>((done) => {
    let left = 12;
    const look = () => { const el = find(); if (el || !left--) done(el); else setTimeout(look, 16); };
    setTimeout(look, 0);
  });
function play(from: HTMLElement, move: () => void, find: () => HTMLElement | null) {
  from.style.viewTransitionName = NAME;
  let to: HTMLElement | null = null;
  stage.busy = true;
  const run = document.startViewTransition(async () => {
    from.style.viewTransitionName = "";
    move();
    to = await until(find);
    if (to) to.style.viewTransitionName = NAME;
  });
  run.finished.finally(() => { stage.busy = false; if (to) to.style.viewTransitionName = ""; });
}

/** The card of an account becomes the head of its page. */
export function grow(card: HTMLElement, to: string) {
  if (still()) return go(to);
  const id = to.split("/")[1];
  play(card, () => go(to), () => document.querySelector(`[data-grown="${CSS.escape(id)}"]`));
}
/** The way back: the head shrinks into the card it came from, where that is on the page. */
export function shrink(back: () => void) {
  const head = document.querySelector<HTMLElement>("[data-grown]");
  if (!head || still()) return back();
  const id = head.dataset.grown!;
  play(head, back, () => (document.querySelector("[data-grown]") ? null : document.querySelector(`[data-konto="${CSS.escape(id)}"]`)));
}
