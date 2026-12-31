import { Card } from "@glimstone/solid";
import { For, Show, createMemo } from "solid-js";
import type { Account, Position } from "./data.ts";
import { euros, farMonth, money, monthName, monthShort } from "./format.ts";
import { t } from "./i18n.ts";
import { nextPayout, paid, thisYear } from "./payouts.ts";
import { open, positionsOf } from "./store.ts";
import { Bar, Row } from "./ui.tsx";

/** What the shares of one depot have paid out this year. */
export function Dividends(props: { a: Account }) {
  const mine = createMemo(() => positionsOf(props.a));
  const of = (p: Position) => paid(thisYear(), [p]);
  const shown = () => mine().filter((p) => p.pieces || of(p));
  const now = () => paid(thisYear(), mine());
  const before = () => paid(String(Number(thisYear()) - 1), mine());
  const compared = () => {
    const sum = euros(Math.abs(now() - before()));
    return before() <= 0 ? t("this year") : now() < before() ? t("this year, {sum} less than last year", { sum }) : t("this year, {sum} more than last year", { sum });
  };
  const next = () => nextPayout(props.a.archived ? [] : mine());
  const months = createMemo(() => Array.from({ length: 12 }, (_, i) => `${thisYear()}-${String(i + 1).padStart(2, "0")}`).map((m) => ({ m, sum: Math.max(0, paid(m, mine())) })));
  const top = () => Math.max(1, ...months().map((x) => x.sum));
  const best = () => Math.max(1, ...mine().map(of));
  return (
    <Card title={t("Dividends")} hueIndex={3}>
      <div class="figure"><b class="glim-num">{money(now())}</b><span class="sb">{compared()}</span></div>
      <div class="months still low bars" role="img" aria-label={months().filter((x) => x.sum).map((x) => `${monthName(x.m)} ${money(x.sum)}`).join(", ") || t("No payout yet")}>
        <For each={months()}>{({ m, sum }) => <span class={sum ? "mon now" : "mon"}><span class="col"><i style={{ height: `${(sum / top()) * 100}%` }} /></span><span>{monthShort(m).charAt(0)}</span></span>}</For>
      </div>
      <div class="rows"><For each={shown()}>{(p) => <Row name={p.name} value={money(of(p))} below={<Bar share={Math.max(0, of(p)) / best()} />} onClick={() => open({ kind: "position", id: p.id })} />}</For></div>
      <Show when={next()}>{(n) => <p class="from after">{t("Another {sum} is expected in {month}.", { sum: money(n().sum), month: farMonth(n().month) })}</p>}</Show>
    </Card>
  );
}
