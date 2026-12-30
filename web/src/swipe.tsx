import { For, Show, createContext, createEffect, createMemo, createSignal, on, onCleanup, untrack, useContext, type Accessor, type JSX } from "solid-js";
import { drag } from "./drag.ts";
import { t } from "./i18n.ts";
import { still } from "./motion.ts";
import { useWidth } from "./ui.tsx";

const Inside = createContext<Accessor<boolean>>(() => false);
/** True for a chart on a strip, where a moving finger turns the page instead of the point. */
export const useInStrip = () => useContext(Inside);

export interface SwipePage { id: string; name: string; body: () => JSX.Element }
const alike = (a: string[], b: string[]) => a.join() === b.join();
/** Pages side by side to swipe through, with their names below. The strip is as high as the page in view. `spread` puts them all on show where there is room. */
export function Swipes(props: { pages: SwipePage[]; at: string; onAt: (id: string) => void; spread?: boolean; class?: string }) {
  let strip!: HTMLDivElement;
  const width = useWidth();
  const open = () => !!props.spread && width() !== "phone";
  const ids = createMemo(() => props.pages.map((p) => p.id), undefined, { equals: alike });
  const now = () => Math.max(0, ids().indexOf(props.at));
  const [seen, setSeen] = createSignal([untrack(now)], { equals: (a, b) => a.length === b.length });
  const see = (pages: number[]) => setSeen((s) => [...new Set([...s, ...pages])]);
  let goal: number | null = null;
  let told = untrack(now);
  drag(() => strip, "x");

  createEffect(on([open, ids], () => {
    const el = strip;
    if (open()) { el.style.height = ""; return; }
    const kids = [...el.children] as HTMLElement[];
    const place = () => el.scrollLeft / Math.max(1, el.clientWidth);
    const fit = () => {
      const pos = Math.min(kids.length - 1, Math.max(0, place()));
      const [a, b] = [Math.floor(pos), Math.ceil(pos)].map((i) => (kids[i].firstElementChild ? kids[i].offsetHeight : 0));
      el.style.height = `${(a || b) + ((b || a) - (a || b)) * (pos % 1)}px`;
    };
    const scrolled = () => {
      if (el.scrollTop) el.scrollTop = 0;
      const pos = place();
      see([Math.floor(pos + 0.01), Math.ceil(pos - 0.01)].filter((i) => i >= 0 && i < kids.length));
      fit();
      const page = Math.min(kids.length - 1, Math.max(0, Math.round(pos)));
      if (goal !== null) { if (Math.abs(pos - goal) > 0.02) return; goal = null; }
      if (page === told) return;
      told = page;
      props.onAt(ids()[page]);
    };
    // Something else that scrolls can stop the way to a page halfway.
    const settle = () => { if (goal !== null) el.scrollTo({ left: goal * el.clientWidth, behavior: "instant" }); };
    const free = () => { goal = null; };
    let wide = el.clientWidth;
    const watch = new ResizeObserver(() => {
      if (el.clientWidth !== wide) { wide = el.clientWidth; el.scrollTo({ left: now() * wide, behavior: "instant" }); }
      fit();
    });
    el.scrollTo({ left: now() * wide, behavior: "instant" });
    fit();
    [el, ...kids].forEach((k) => watch.observe(k));
    el.addEventListener("scroll", scrolled, { passive: true });
    el.addEventListener("scrollend", settle);
    el.addEventListener("pointerdown", free);
    el.addEventListener("wheel", free, { passive: true });
    onCleanup(() => { watch.disconnect(); el.removeEventListener("scroll", scrolled); el.removeEventListener("scrollend", settle); el.removeEventListener("pointerdown", free); el.removeEventListener("wheel", free); });
  }));

  createEffect(on(now, (page) => {
    if (open() || told === page) return;
    told = page;
    goal = page;
    see([page]);
    strip.scrollTo({ left: page * strip.clientWidth, behavior: still() ? "instant" : "smooth" });
  }, { defer: true }));

  const pageOf = (id: string) => props.pages.find((p) => p.id === id);
  return (
    <div class={`swipes ${props.class ?? ""}`} data-spread={open() ? "" : undefined}>
      <div ref={strip} class="swipe">
        <Inside.Provider value={() => !open()}>
          <For each={ids()}>{(id, i) => <div class="swipe-page" inert={!open() && i() !== now()}><Show when={open() || seen().includes(i())}>{untrack(() => pageOf(id)!.body())}</Show></div>}</For>
        </Inside.Provider>
      </div>
      <Show when={!open()}>
        <div class="swipe-dots" role="group" aria-label={t("View")}><For each={ids()}>{(id) => <button type="button" aria-pressed={id === props.at} onClick={() => props.onAt(id)}>{pageOf(id)?.name}</button>}</For></div>
      </Show>
    </div>
  );
}
