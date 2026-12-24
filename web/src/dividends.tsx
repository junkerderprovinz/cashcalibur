import { Card } from "@glimstone/solid";
import { For, Show, createMemo } from "solid-js";
import { thisMonth, today } from "./calendar.ts";
import { total, type Account, type Position } from "./data.ts";
import { euros, farMonth, money, monthName, monthShort } from "./format.ts";
import { monthAfter } from "./rhythm.ts";
import { state } from "./state.ts";
import { open, positionsOf } from "./store.ts";
import { Bar, Row } from "./ui.tsx";

const thisYear = () => today().slice(0, 4);
const payouts = (during: string) => state.bookings.filter((b) => b.position && b.day.startsWith(during));
export const paid = (year = thisYear(), position?: string) => total(payouts(year).filter((b) => !position || b.position === position));
/** The next month something is paid out, with what today's pieces would bring. */
export function nextPayout(among: Position[] = state.positions) {
  for (let m = monthAfter(thisMonth()), i = 0; i < 12; m = monthAfter(m), i++) {
    const list = among.filter((p) => p.pays.months.includes(Number(m.slice(5))));
    if (list.length) return { month: m, sum: list.reduce((s, p) => s + p.pieces * p.pays.each, 0), names: list.map((p) => p.name) };
  }
  return null;
}

/** What the shares of one depot have paid out this year. */
export function Dividends(props: { a: Account }) {
  const mine = createMemo(() => positionsOf(props.a));
  const list = (during: string) => payouts(during).filter((b) => mine().some((p) => p.id === b.position));
  const now = () => total(list(thisYear()));
  const before = () => total(list(String(Number(thisYear()) - 1)));
  const next = () => nextPayout(mine());
  const months = createMemo(() => Array.from({ length: 12 }, (_, i) => `${thisYear()}-${String(i + 1).padStart(2, "0")}`).map((m) => ({ m, sum: total(list(m)) })));
  const top = () => Math.max(1, ...months().map((x) => x.sum));
  const best = () => Math.max(1, ...mine().map((p) => paid(thisYear(), p.id)));
  return (
    <Card title="Dividenden" hueIndex={3}>
      <div class="figure"><b class="glim-num">{money(now())}</b><span class="sb">in diesem Jahr{before() > 0 && `, ${euros(Math.abs(now() - before()))} ${now() < before() ? "weniger" : "mehr"} als im letzten`}</span></div>
      <div class="months still low bars" role="img" aria-label={months().filter((x) => x.sum).map((x) => `${monthName(x.m)} ${money(x.sum)}`).join(", ") || "Noch keine Auszahlung"}>
        <For each={months()}>{({ m, sum }) => <span class={sum ? "mon now" : "mon"}><span class="col"><i style={{ height: `${(sum / top()) * 100}%` }} /></span><span>{monthShort(m).charAt(0)}</span></span>}</For>
      </div>
      <div class="rows"><For each={mine()}>{(p) => <Row name={p.name} value={money(paid(thisYear(), p.id))} below={<Bar share={paid(thisYear(), p.id) / best()} />} onClick={() => open({ kind: "position", id: p.id })} />}</For></div>
      <Show when={next()}>{(n) => <p class="from after">Im {farMonth(n().month)} kommen voraussichtlich {money(n().sum)} dazu.</p>}</Show>
    </Card>
  );
}
