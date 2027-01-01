import { For, Index, Show, createMemo, createSignal, onCleanup, onMount, untrack } from "solid-js";
import { thisMonth } from "./calendar.ts";
import { drag } from "./drag.ts";
import { euros, monthName } from "./format.ts";
import { Glad } from "./glad.tsx";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";
import { still } from "./motion.ts";
import { ownFigure } from "./persons.ts";
import { monthSlides, yearSlides, type Slide } from "./slides.ts";
import { open } from "./store.ts";
import { Action, Bar, Picture, go, hue } from "./ui.tsx";

export function YearReview() {
  const year = untrack(thisMonth).slice(0, 4);
  return <Review label={t("Your year {year}", { year })} slides={() => yearSlides(year)} />;
}
export const MonthReview = (props: { month: string }) => <Review label={t("Your {month}", { month: monthName(props.month) })} slides={() => monthSlides(props.month)} />;

/** Pictures to swipe through, one thought on each. */
function Review(props: { label: string; slides: () => Slide[] }) {
  let strip!: HTMLDivElement;
  const list = createMemo(() => props.slides());
  const [at, setAt] = createSignal(0);
  drag(() => strip, "x");
  onMount(() => {
    const key = (e: KeyboardEvent) => { const by = { ArrowRight: 1, ArrowLeft: -1 }[e.key]; if (by) strip.scrollBy({ left: by * strip.clientWidth, behavior: "instant" }); };
    addEventListener("keydown", key);
    onCleanup(() => removeEventListener("keydown", key));
  });
  const to = (i: number) => strip.scrollTo({ left: Math.max(0, Math.min(list().length - 1, i)) * strip.clientWidth, behavior: still() ? "instant" : "smooth" });
  const last = () => at() === list().length - 1;
  return (
    <div class="review">
      <div class="review-dots" role="group" aria-label={t("Pages")}><Index each={list()}>{(_, i) => <button type="button" aria-label={t("Page {n} of {count}", { n: i + 1, count: list().length })} aria-current={i === at() ? "step" : undefined} data-done={i <= at() ? "" : undefined} onClick={() => to(i)} />}</Index></div>
      <div ref={strip} class="review-strip" role="group" aria-label={props.label} onScroll={() => setAt(Math.round(strip.scrollLeft / Math.max(1, strip.clientWidth)))}>
        <Index each={list()}>
          {(s, i) => (
            <section class="slide glim-hue-own" style={hue(s().tint)} data-on={i === at() ? "" : undefined} aria-hidden={i !== at()}>
              <span class="slide-art"><Show when={i === 0 && ownFigure()} fallback={<Picture art={s().art} letter={s().big} />}>{(me) => <Glad me={me()} art={s().art} leaps />}</Show></span>
              <p class="slide-over">{s().over}</p>
              <p class={s().big.length > 14 ? "slide-big long" : "slide-big"}>{s().big}</p>
              <p class="slide-text">{s().text}</p>
              <Show when={s().bars}>{(bars) => <div class="slide-bars"><For each={bars()}>{(b) => <span><span>{b.name}</span><b class="glim-num">{euros(b.sum)}</b><Bar share={b.share} tint={b.tint} /></span>}</For></div>}</Show>
              <Show when={s().explains}>{(month) => <Action label={t("Explain this")} glyph="IconKi" class="slide-more" onClick={() => open({ kind: "ki-month", month: month() })} />}</Show>
            </section>
          )}
        </Index>
      </div>
      <div class="review-foot">
        <button type="button" class="btn" disabled={at() === 0} onClick={() => to(at() - 1)}><Glyph name="IconBack" size={16} /><span class="lb">{t("Back")}</span></button>
        <button type="button" class="btn main" onClick={() => (last() ? go("uebersicht") : to(at() + 1))}><Glyph name={last() ? "IconCheck" : "IconForward"} size={16} /><span class="lb">{last() ? t("Done") : t("Continue")}</span></button>
      </div>
    </div>
  );
}
