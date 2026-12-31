import { For, Show, createEffect, createSignal, untrack, type Accessor } from "solid-js";
import { confirmed } from "./access.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import type { Account } from "./data.ts";
import { money } from "./format.ts";
import { named, t } from "./i18n.ts";
import { SEEING, Seers, turnFor } from "./people.tsx";
import { given, others } from "./persons.ts";
import { actAll, state } from "./state.ts";
import { attempt, worthOf } from "./store.ts";
import { Action, Facts, Row, Tile, steps, type FrameParts } from "./ui.tsx";
import { forwardFoot } from "./way.tsx";
import { brought, fresh, joining, left } from "./whose.ts";

/** The account of a bank and what the user keeps by hand that it could be. `apart` is there while it can still stay on its own. */
export const OwnPick = (props: { a: Account; own: Account[]; picked?: Account; onPick: (own?: string) => void; apart?: boolean }) => (
  <div class="stack">
    <Facts list={[[t("Bank"), props.a.bank && named(props.a.bank)], [t("Account"), named(props.a.name)], [t("Balance"), money(worthOf(props.a))]]} />
    <p class="said">{t("Do you already keep it here? Then tap it. Your old transactions stay and are matched with those from the bank.")}</p>
    <div class="rows">
      <Show when={props.apart}><Row name={t("A new account")} tile={<Tile glyph="IconAdd" />} plain picked={!props.picked} onClick={() => props.onPick()} /></Show>
      <For each={props.own}>{(own) => <Row name={named(own.name)} tile={<AccountTile a={own} />} value={money(worthOf(own))} plain picked={own.id === props.picked?.id} onClick={() => props.onPick(own.id)} />}</For>
    </div>
  </div>
);

const waiting = (bank: string): FrameParts => ({ title: named(bank), body: <div class="blank small"><Tile glyph="IconSync" /><h2>{t("Asking the bank")}</h2></div> });
/** Runs once there is something to ask about, or once the bank has nothing more to bring. */
const onceThere = (bank: string, list: () => Account[], there: (list: Account[]) => void, nothing: () => void) => {
  let over = false;
  createEffect(() => {
    const found = list();
    if (over || (!found.length && state.banks.find((b) => b.name === bank)?.loading)) return;
    over = true;
    untrack(() => (found.length ? there(found) : nothing()));
  });
};

/** Asks who else sees what has just come. */
export function whoSees(name: string, since: number, done: () => void): Accessor<FrameParts> {
  const [come, setCome] = createSignal(false);
  onceThere(name, () => fresh(since), () => setCome(true), done);
  const list = () => fresh(since);
  const ids = () => list().map((a) => a.id);
  const everywhere = () => others().map((p) => p.id).filter((id) => list().every((a) => given(a).includes(id)));
  return steps(come, (there) => !there ? waiting(name) : {
    title: t("Share|an account"), hint: SEEING,
    body: (
      <div class="stack">
        <p class="said">{list().length === 1 ? t("Who else should see {name}?", { name: named(list()[0].name) }) : t("Who else should see the {n} accounts from {bank}? You can change it for each account later.", { n: list().length, bank: named(name) })}</p>
        <Seers value={everywhere()} of={list()} onTurn={(person) => void turnFor(ids(), person)} />
      </div>
    ),
    foot: <Action label={t("Done")} glyph="IconCheck" main onClick={done} />,
  });
}

/** Asks for every account a bank has brought since then which one of the user's own it is. Nothing is joined before the end, so whoever leaves half way keeps them apart. */
export function whichAccount(bank: string, since: number, done: () => void): Accessor<FrameParts> {
  const [asked, setAsked] = createSignal<Account[]>([]);
  const [at, setAt] = createSignal<number>();
  const [picks, setPicks] = createSignal<Record<string, string | undefined>>({});
  const { busy, run } = useBusy();
  onceThere(bank, () => brought(since), (list) => { setAsked(list); setAt(0); }, done);
  const free = (a: Account) => left(a, asked(), picks());
  const picked = (a: Account) => free(a).find((own) => own.id === picks()[a.id]);
  const finish = () => run(async () => {
    const joins = asked().flatMap((a) => { const own = picked(a); return own ? joining(a, own) : []; });
    if (!joins.length || (await attempt(confirmed(() => actAll(joins).then(() => true))))) done();
  });
  return steps(at, (i) => {
    if (i === undefined) return waiting(bank);
    const a = asked()[i];
    const next = () => asked().findIndex((b, j) => j > i && free(b).length > 0);
    const before = asked().findLastIndex((b, j) => j < i && free(b).length > 0);
    const go = () => (next() < 0 ? void finish() : setAt(next()));
    const pick = (own?: string) => { if (!busy()) setPicks({ ...picks(), [a.id]: own }); };
    const back = before < 0 ? undefined : () => setAt(before);
    const label = () => (next() < 0 ? t("Done") : t("Continue"));
    const glyph = () => (next() < 0 ? "IconCheck" : "IconForward");
    return {
      title: t("Which account is this?"), at: a.id, back,
      body: <OwnPick a={a} own={free(a)} picked={picked(a)} onPick={pick} apart />,
      foot: back ? forwardFoot(back, label(), glyph(), go, busy) : <Action label={label()} glyph={glyph()} main disabled={busy()} onClick={go} />,
    };
  });
}
