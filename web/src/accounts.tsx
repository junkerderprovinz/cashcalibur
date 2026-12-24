import { Show, type JSX } from "solid-js";
import { fetched, isCut, soon } from "./bank-times.ts";
import { Svg, lookOf, paint, type Look } from "./bank-tile.tsx";
import type { Account } from "./data.ts";
import { euros, money } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { grow } from "./grow.ts";
import { state } from "./state.ts";
import { synced, worthOf } from "./store.ts";
import { Picture } from "./ui.tsx";

const BankMark = (props: { look: Look }) => <Show when={props.look.mark} fallback={<Glyph name="IconBank" size={22} />}>{(code) => <Svg code={code()} class="account-mark" />}</Show>;
const Portrait = (props: { a: Account; class: string }) => <span class={props.class} aria-hidden="true"><Picture art={props.a.art ?? "boerse"} /></span>;
const pocketMark = (a: Account) => (
  <Show when={a.bank !== null} fallback={<Portrait a={a} class="pickaccount-art" />}>
    <Show when={lookOf(a.bank).mark} fallback={<Glyph name="IconBank" size={22} />}>{(code) => <Svg code={code()} class="bank-mark" />}</Show>
  </Show>
);
/** The bank as it writes itself, or its mark beside its name. */
const Letterhead = (props: { bank: string }) => (
  <Show when={lookOf(props.bank).word} fallback={<><BankMark look={lookOf(props.bank)} /><b>{props.bank}</b></>}>
    {(word) => <><Svg code={word()} class="account-word" /><span class="glim-sr-only">{props.bank}</span></>}
  </Show>
);
/** The mark once more, large and faint behind the card. */
const Ghost = (props: { bank: string | null }) => <Show when={props.bank !== null && !lookOf(props.bank).plain && lookOf(props.bank).mark}>{(code) => <Svg code={code()} class="account-ghost" />}</Show>;

/** An account to switch on or off, small enough that several fit side by side. */
export const AccountChip = (props: { a: Account; on: boolean; onClick: () => void }) => (
  <button type="button" class={props.a.archived ? "pickaccount shelved" : "pickaccount"} aria-pressed={props.on} aria-label={`${props.a.name}, ${money(worthOf(props.a))}`} style={paint(lookOf(props.a.bank))} onClick={() => props.onClick()}>
    <span class="pickaccount-top">{pocketMark(props.a)}<i aria-hidden="true"><Show when={props.on}><Glyph name="IconCheck" size={12} /></Show></i></span>
    <span class="pickaccount-name">{props.a.name}</span>
    <b class="glim-num">{euros(worthOf(props.a))}</b>
  </button>
);

export function AccountCard(props: { a: Account }) {
  const bank = () => state.banks.find((b) => b.name === props.a.bank);
  const hand = () => props.a.bank === null;
  const name = () => (props.a.archived ? (hand() ? "Archiviert" : `${props.a.name}, archiviert`) : hand() ? "Von Hand geführt" : props.a.name);
  return (
    <button type="button" class={props.a.archived ? "account archived" : "account"} style={paint(lookOf(props.a.bank))} data-konto={props.a.id} onClick={(e) => grow(e.currentTarget, `konto/${props.a.id}`)}>
      <Show when={hand()} fallback={<Ghost bank={props.a.bank} />}><Portrait a={props.a} class="account-art" /></Show>
      <span class="account-top"><Show when={props.a.bank} fallback={<b>{props.a.name}</b>}>{(name) => <Letterhead bank={name()} />}</Show></span>
      <span class="account-foot">
        <span>
          <span class="account-name">{name()}</span>
          <Show when={!hand() && !props.a.archived}>
            <span class="account-state"><Glyph name={synced(props.a) ? "IconSync" : "IconPencil"} size={12} /><Show when={bank()} fallback="nicht mehr verbunden">{(b) => (soon(b()) ? `Zugriff ${soon(b())}` : isCut(b()) ? "Zugriff fehlt" : fetched(b()))}</Show></span>
          </Show>
        </span>
        <span class="account-sum glim-num">{money(worthOf(props.a))}</span>
      </span>
    </button>
  );
}
/** The same account as one low line, for people with many of them. */
export const AccountLine = (props: { a: Account }) => (
  <button type="button" class={props.a.archived ? "accountline archived" : "accountline"} style={paint(lookOf(props.a.bank))} data-konto={props.a.id} aria-label={`${props.a.name}, ${props.a.bank ?? "von Hand geführt"}, ${money(worthOf(props.a))}`} onClick={(e) => grow(e.currentTarget, `konto/${props.a.id}`)}>
    <Show when={props.a.bank === null} fallback={<BankMark look={lookOf(props.a.bank)} />}><Portrait a={props.a} class="accountline-art" /></Show>
    <span class="accountline-name">{props.a.name}</span>
    <b class="glim-num">{money(worthOf(props.a))}</b>
  </button>
);
/** One account in a card with others, small enough that several fit side by side. */
export const AccountPocket = (props: { a: Account }) => (
  <button type="button" class="pickaccount" style={paint(lookOf(props.a.bank))} data-konto={props.a.id} aria-label={`${props.a.name}, ${money(worthOf(props.a))}`} onClick={(e) => grow(e.currentTarget, `konto/${props.a.id}`)}>
    <span class="pickaccount-top">{pocketMark(props.a)}</span>
    <span class="pickaccount-name">{props.a.name}</span>
    <b class="glim-num">{money(worthOf(props.a))}</b>
  </button>
);

/** The head of an account's page, in the colours of its bank. Its card grows into it. */
export const AccountHead = (props: { a: Account; children: JSX.Element }) => (
  <section class={props.a.archived ? "accounthead archived" : "accounthead"} style={paint(lookOf(props.a.bank))} data-grown={props.a.id}>
    <Ghost bank={props.a.bank} />
    <span class="account-top">
      <Show when={props.a.bank} fallback={<><Portrait a={props.a} class="accounthead-art" /><b>Von Hand geführt</b></>}>{(name) => <Letterhead bank={name()} />}</Show>
      <Show when={props.a.archived}><span class="badge">Archiviert</span></Show>
    </span>
    {props.children}
  </section>
);
