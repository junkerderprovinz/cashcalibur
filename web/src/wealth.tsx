import { For, Show, createMemo, createSignal } from "solid-js";
import { euros } from "./format.ts";
import { t } from "./i18n.ts";
import { active, overdrawnKinds, worthByKind, worthOf } from "./store.ts";
import { Swipes, type SwipePage } from "./swipe.tsx";
import { Curve, hue, type Point } from "./ui.tsx";

const R = 42;
const ROUND = 2 * Math.PI * R;
/** Everything there is, by kind. A tap on a part or its line puts it into the middle. */
function Donut() {
  const [at, setAt] = createSignal<string | null>(null);
  const list = createMemo(worthByKind);
  const all = () => active().reduce((s, a) => s + worthOf(a), 0);
  const drawn = () => list().reduce((s, k) => s + k.sum, 0);
  const arcs = createMemo(() => {
    const gap = list().length > 1 ? 1.6 : 0;
    let from = 0;
    return list().map((k) => { const len = (k.sum / drawn()) * ROUND; const start = from; from += len; return { ...k, len: Math.max(1, len - gap), start }; });
  });
  const here = () => list().find((k) => k.kind === at());
  const share = (n: number) => t("{n}%", { n: Math.max(1, Math.round((n / drawn()) * 100)) });
  const tap = (kind: string) => setAt(at() === kind ? null : kind);
  return (
    <div class="donut">
      <div class="donut-ring">
        <svg viewBox="0 0 100 100" aria-hidden="true">
          <For each={arcs()} fallback={<circle class="bare" cx="50" cy="50" r={R} />}>{(k) => <circle class={at() && at() !== k.kind ? "glim-hue-own dim" : "glim-hue-own"} style={hue(k.tint)} cx="50" cy="50" r={R} stroke-dasharray={`${k.len} ${ROUND - k.len}`} stroke-dashoffset={-k.start} onClick={() => tap(k.kind)} />}</For>
        </svg>
        <span class="donut-mid"><b class="glim-num">{here() ? share(here()!.sum) : euros(all())}</b><span>{here()?.name ?? t("in total")}</span></span>
      </div>
      <ul class="donut-key" aria-label={t("Net worth by type")}>
        <For each={list()}>{(k) => <li><button type="button" aria-pressed={at() === k.kind} onClick={() => tap(k.kind)}><i class="glim-hue-own" style={hue(k.tint)} aria-hidden="true" /><span>{k.name}<small>{share(k.sum)}</small></span><b class="glim-num">{euros(k.sum)}</b></button></li>}</For>
        <For each={overdrawnKinds()}>{(k) => <li class="below"><span>{k.name}</span><b class="glim-num">{euros(k.sum)}</b></li>}</For>
      </ul>
    </div>
  );
}

/** The curve and the split side by side on a strip to swipe. Where there is room both simply stand there. A page without anything to draw is left out. */
export function WealthPager(props: { points: Point[]; at: number; onPick: (i: number) => void }) {
  const [page, setPage] = createSignal("verlauf");
  const some = createMemo(() => worthByKind().length + overdrawnKinds().length > 0);
  const pages = (): SwipePage[] => [
    ...(props.points.length > 1 ? [{ id: "verlauf", name: t("Trend"), body: () => <Curve points={props.points} at={props.at} onPick={(i) => props.onPick(i)} label={t("Month")} /> }] : []),
    ...(some() ? [{ id: "aufteilung", name: t("Split|net worth"), body: () => <Donut /> }] : []),
  ];
  return <Show when={pages().length > 0}><Swipes class="wealth" spread at={page()} onAt={setPage} pages={pages()} /></Show>;
}
