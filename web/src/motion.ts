import { createEffect, on, onCleanup } from "solid-js";

/** Nothing moves by script when the system or the user asked for calm. */
export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.dataset.motion === "off";
/** Reads a duration of the chosen level, in milliseconds. */
export function span(token: string) {
  const v = getComputedStyle(document.documentElement).getPropertyValue(token).trim();
  return v.endsWith("ms") ? parseFloat(v) : parseFloat(v) * 1000 || 0;
}
/** Set while one card grows into a page, since its picture is taken at that moment. */
export const stage = { busy: false };

const BLOCKS = ".glim-panel, .account, .accountline";
/** Cards come in when they are scrolled to. Until then everything that moves in them waits. */
export function arrive(view: () => HTMLElement, key: () => unknown) {
  createEffect(on(key, () => {
    if (still() || stage.busy) return;
    const list = [...view().querySelectorAll<HTMLElement>(BLOCKS)].filter((el) => !el.parentElement?.closest(BLOCKS));
    const timers: number[] = [];
    const watch = new IntersectionObserver((entries) => {
      entries.filter((e) => e.isIntersecting).forEach((e, i) => {
        const el = e.target as HTMLElement;
        watch.unobserve(el);
        el.style.setProperty("--n", String(i));
        el.dataset.in = "1";
        timers.push(window.setTimeout(() => { delete el.dataset.in; el.style.removeProperty("--n"); }, 1800));
      });
    }, { root: view(), rootMargin: "0px 0px -24px" });
    for (const el of list) { el.dataset.in = "0"; watch.observe(el); }
    onCleanup(() => { watch.disconnect(); timers.forEach(clearTimeout); list.forEach((el) => { delete el.dataset.in; }); });
  }));
}

/** Coins that jump out of a picture, for the moment something was put aside. */
export function burst(from: Element | null | undefined) {
  if (!from || still()) return;
  const box = from.getBoundingClientRect();
  const home = from.closest(".app");
  if (!home) return;
  const app = home.getBoundingClientRect();
  const scale = app.width / (home as HTMLElement).offsetWidth || 1;
  const long = span("--ct-coin-dur") * 0.6;
  for (let i = 0; i < 14; i++) {
    const coin = Object.assign(document.createElement("i"), { className: "coin-fly" });
    coin.style.insetInlineStart = `${(box.left + box.width / 2 - app.left) / scale}px`;
    coin.style.top = `${(box.top + box.height / 2 - app.top) / scale}px`;
    home.append(coin);
    const a = -Math.PI * (0.12 + 0.76 * (i / 13));
    const far = 70 + ((i * 37) % 50);
    const [x, y] = [Math.cos(a) * far, Math.sin(a) * far];
    coin.animate([
      { transform: "translate(-50%, -50%) scale(0.3)", opacity: 1 },
      { transform: `translate(calc(-50% + ${x}px), calc(-50% + ${y}px)) rotateY(${360 + i * 60}deg)`, opacity: 1, offset: 0.45, easing: "cubic-bezier(0.4, 0, 1, 1)" },
      { transform: `translate(calc(-50% + ${x * 1.5}px), calc(-50% + ${y + 190}px)) rotateY(${900 + i * 60}deg)`, opacity: 0 },
    ], { duration: long + i * 24, easing: "cubic-bezier(0.1, 0.7, 0.3, 1)" }).finished.finally(() => coin.remove());
  }
}
