import { Show, type JSX } from "solid-js";
import { fetched, isCut, soon } from "./bank-times.ts";
import { Svg, accountArt, accountLook, backdrop, isPictured, paint, type Look } from "./bank-tile.tsx";
import type { Account } from "./data.ts";
import { euros } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { grow } from "./grow.ts";
import { named, t } from "./i18n.ts";
import { heldBy } from "./persons.ts";
import { worthText } from "./prices.ts";
import { bankOf, synced } from "./store.ts";
import { Picture } from "./ui.tsx";

const BankMark = (props: { look: Look }) => <Show when={props.look.mark} fallback={<Glyph name="IconBank" size={22} />}>{(code) => <Svg code={code()} class="account-mark" />}</Show>;
const Portrait = (props: { a: Account; class: string }) => <span class={props.class} aria-hidden="true"><Picture art={accountArt(props.a)} /></span>;
const pocketMark = (a: Account) => (
  <Show when={!isPictured(a)} fallback={<Portrait a={a} class="pickaccount-art" />}>
    <Show when={accountLook(a).mark} fallback={<Glyph name="IconBank" size={22} />}>{(code) => <Svg code={code()} class="bank-mark" />}</Show>
  </Show>
);
/** The bank as it writes itself, or its mark beside its name. */
const Letterhead = (props: { look: Look; name: string }) => (
  <Show when={props.look.word} fallback={<><BankMark look={props.look} /><b>{props.name}</b></>}>
    {(word) => <><Svg code={word()} class="account-word" /><span class="glim-sr-only">{props.name}</span></>}
  </Show>
);
/** The mark or the picture once more, large and faint behind the card. */
const Ghost = (props: { a: Account }) => {
  const behind = () => backdrop(props.a);
  return (
    <Show when={behind().mark} fallback={<span class={behind().art ? "account-ghost pictured" : "account-ghost"} aria-hidden="true"><Show when={behind().art} fallback={<Glyph name={behind().glyph!} />}>{(art) => <Picture art={art()} />}</Show></span>}>
      {(code) => <Svg code={code()} class="account-ghost" />}
    </Show>
  );
};

const Holder = (props: { a: Account }) => <Show when={heldBy(props.a)}>{(said) => <span class="holder">{said()}</span>}</Show>;
const spoken = (a: Account) => [named(a.name), heldBy(a)].filter(Boolean).join(", ");

/** An account to switch on or off, small enough that several fit side by side. */
export const AccountChip = (props: { a: Account; on: boolean; onClick: () => void }) => (
  <button type="button" class={props.a.archived ? "pickaccount shelved" : "pickaccount"} aria-pressed={props.on} aria-label={`${spoken(props.a)}, ${worthText(props.a)}`} style={paint(accountLook(props.a))} onClick={() => props.onClick()}>
    <span class="pickaccount-top">{pocketMark(props.a)}<i aria-hidden="true"><Show when={props.on}><Glyph name="IconCheck" size={12} /></Show></i></span>
    <span class="pickaccount-name">{named(props.a.name)}</span>
    <Holder a={props.a} />
    <b class="glim-num">{worthText(props.a, euros)}</b>
  </button>
);

export function AccountCard(props: { a: Account }) {
  const hand = () => props.a.bank === null;
  const name = () => (props.a.archived ? (hand() ? t("Archived") : t("{name}, archived", { name: named(props.a.name) })) : hand() ? t("Kept by hand") : named(props.a.name));
  return (
    <button type="button" class={props.a.archived ? "account archived" : "account"} style={paint(accountLook(props.a))} data-konto={props.a.id} onClick={(e) => grow(e.currentTarget, `konto/${props.a.id}`)}>
      <Ghost a={props.a} />
      <span class="account-top"><Show when={!isPictured(props.a)} fallback={<><Portrait a={props.a} class="accounthead-art" /><b>{named(props.a.name)}</b></>}><Letterhead look={accountLook(props.a)} name={named(props.a.bank ?? props.a.name)} /></Show></span>
      <span class="account-foot">
        <span>
          <span class="account-name">{name()}</span>
          <Holder a={props.a} />
          <Show when={!heldBy(props.a) && !hand() && !props.a.archived}>
            <span class="account-state"><Glyph name={synced(props.a) ? "IconSync" : "IconPencil"} size={12} /><Show when={bankOf(props.a)} fallback={t("no longer connected")}>{(b) => (soon(b()) ? t("Access: {time}", { time: soon(b())! }) : isCut(b()) ? t("No access") : fetched(b()))}</Show></span>
          </Show>
        </span>
        <span class="account-sum glim-num">{worthText(props.a)}</span>
      </span>
    </button>
  );
}
/** The same account as one low line, for people with many of them. */
export const AccountLine = (props: { a: Account }) => (
  <button type="button" class={props.a.archived ? "accountline archived" : "accountline"} style={paint(accountLook(props.a))} data-konto={props.a.id} aria-label={`${spoken(props.a)}, ${props.a.bank ? named(props.a.bank) : t("kept by hand")}, ${worthText(props.a)}`} onClick={(e) => grow(e.currentTarget, `konto/${props.a.id}`)}>
    <Show when={isPictured(props.a)} fallback={<BankMark look={accountLook(props.a)} />}><Portrait a={props.a} class="accountline-art" /></Show>
    <span class="accountline-name">{named(props.a.name)}<Holder a={props.a} /></span>
    <b class="glim-num">{worthText(props.a)}</b>
  </button>
);
/** One account in a card with others, small enough that several fit side by side. */
export const AccountPocket = (props: { a: Account }) => (
  <button type="button" class="pickaccount" style={paint(accountLook(props.a))} data-konto={props.a.id} aria-label={`${spoken(props.a)}, ${worthText(props.a)}`} onClick={(e) => grow(e.currentTarget, `konto/${props.a.id}`)}>
    <span class="pickaccount-top">{pocketMark(props.a)}</span>
    <span class="pickaccount-name">{named(props.a.name)}</span>
    <Holder a={props.a} />
    <b class="glim-num">{worthText(props.a)}</b>
  </button>
);

/** The head of an account's page, in the colours of its bank. Its card grows into it. */
export const AccountHead = (props: { a: Account; children: JSX.Element }) => (
  <section class={props.a.archived ? "accounthead archived" : "accounthead"} style={paint(accountLook(props.a))} data-grown={props.a.id}>
    <Ghost a={props.a} />
    <span class="account-top">
      <Show when={!isPictured(props.a)} fallback={<><Portrait a={props.a} class="accounthead-art" /><b>{t("Kept by hand")}</b></>}><Letterhead look={{ ...accountLook(props.a), ...(props.a.bank === null && { word: undefined }) }} name={props.a.bank === null ? t("Kept by hand") : named(props.a.bank)} /></Show>
      <Show when={props.a.archived}><span class="badge">{t("Archived")}</span></Show>
    </span>
    {props.children}
  </section>
);
