import { For, Show, createEffect, createSignal, untrack, type Accessor } from "solid-js";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import type { Account } from "./data.ts";
import { money } from "./format.ts";
import { actAll, state } from "./state.ts";
import { attempt, worthOf } from "./store.ts";
import { Action, Facts, Row, Tile, steps, type FrameParts } from "./ui.tsx";
import { forwardFoot } from "./way.tsx";
import { brought, joining, left } from "./whose.ts";

/** The account of a bank and what the user keeps by hand that it could be. `apart` is there while it can still stay on its own. */
export const OwnPick = (props: { a: Account; own: Account[]; picked?: Account; onPick: (own?: string) => void; apart?: boolean }) => (
  <div class="stack">
    <Facts list={[["Bank", props.a.bank], ["Konto", props.a.name], ["Stand", money(worthOf(props.a))]]} />
    <p class="said">Führst du es hier schon? Dann tipp es an. Deine alten Buchungen bleiben und werden mit denen der Bank abgeglichen.</p>
    <div class="rows">
      <Show when={props.apart}><Row name="Ein neues Konto" tile={<Tile glyph="IconAdd" />} plain picked={!props.picked} onClick={() => props.onPick()} /></Show>
      <For each={props.own}>{(own) => <Row name={own.name} tile={<AccountTile a={own} />} value={money(worthOf(own))} plain picked={own.id === props.picked?.id} onClick={() => props.onPick(own.id)} />}</For>
    </div>
  </div>
);

/** Asks for every account a bank has brought since then which one of the user's own it is. Nothing is joined before the end, so whoever leaves half way keeps them apart. */
export function whichAccount(bank: string, since: number, done: () => void): Accessor<FrameParts> {
  const [asked, setAsked] = createSignal<Account[]>([]);
  const [at, setAt] = createSignal<number>();
  const [picks, setPicks] = createSignal<Record<string, string | undefined>>({});
  const { busy, run } = useBusy();
  createEffect(() => {
    if (at() !== undefined) return;
    const list = brought(since);
    if (list.length) {
      setAsked(list);
      setAt(0);
    } else if (!state.banks.find((b) => b.name === bank)?.loading) untrack(done);
  });
  const free = (a: Account) => left(a, asked(), picks());
  const picked = (a: Account) => free(a).find((own) => own.id === picks()[a.id]);
  const finish = () => run(async () => {
    const joins = asked().flatMap((a) => { const own = picked(a); return own ? joining(a, own) : []; });
    if (!joins.length || (await attempt(actAll(joins).then(() => true)))) done();
  });
  return steps(at, (i) => {
    if (i === undefined) return { title: bank, body: <div class="blank small"><Tile glyph="IconSync" /><h2>Die Bank wird gefragt</h2></div> };
    const a = asked()[i];
    const next = () => asked().findIndex((b, j) => j > i && free(b).length > 0);
    const before = asked().findLastIndex((b, j) => j < i && free(b).length > 0);
    const go = () => (next() < 0 ? void finish() : setAt(next()));
    const pick = (own?: string) => { if (!busy()) setPicks({ ...picks(), [a.id]: own }); };
    const back = before < 0 ? undefined : () => setAt(before);
    const label = () => (next() < 0 ? "Fertig" : "Weiter");
    const glyph = () => (next() < 0 ? "IconCheck" : "IconForward");
    return {
      title: "Welches Konto ist das?", at: a.id, back,
      body: <OwnPick a={a} own={free(a)} picked={picked(a)} onPick={pick} apart />,
      foot: back ? forwardFoot(back, label(), glyph(), go, busy) : <Action label={label()} glyph={glyph()} main disabled={busy()} onClick={go} />,
    };
  });
}
