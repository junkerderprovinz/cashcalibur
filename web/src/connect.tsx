import type { TileMark } from "@glimstone/core";
import { ConnectionRow } from "@glimstone/solid";
import { Show, createEffect, createRoot, createSignal, on, onCleanup, untrack, type Accessor, type JSX } from "solid-js";
import { bankTile } from "./bank-tile.tsx";
import { fetched, isCut, soon } from "./bank-times.ts";
import { useBusy } from "./busy.ts";
import { allowed, cameBack, landed } from "./came-back.ts";
import { EXCHANGES, exchangeMark } from "./coins.tsx";
import { byEnable, renewEnable } from "./connect-enable.tsx";
import { byFints } from "./connect-fints.tsx";
import { byFile, byHand } from "./connect-hand.tsx";
import { byAddress, byExchange, byRoute } from "./connect-keys.tsx";
import type { Bank, BankWay } from "./data.ts";
import { farDay } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { named, plural, t } from "./i18n.ts";
import { others } from "./persons.ts";
import { sentence } from "./refusals.ts";
import { state, type Landed } from "./state.ts";
import { accountsAt, close, closeWithout, fetchNow, open, say, tell } from "./store.ts";
import { BUTTONS, REMOVE_ASK, STATES, useTest } from "./sure.ts";
import { Tiles, type Choice } from "./tiles.tsx";
import { Action, Facts, SheetFrame, Shut, go, nav, type FrameParts } from "./ui.tsx";
import { walk, type Way } from "./way.tsx";
import { MONO, WAY_MARKS } from "./way-marks.ts";
import { ROUTES } from "./ways.ts";
import { whichAccount, whoSees } from "./which-account.tsx";
import { brought, byHand as keptByHand, fresh, newest } from "./whose.ts";

const FETCHES = t("Fetches transactions itself");
const LANDS = t("More countries");
const COINS = t("Crypto");
const ALONE = t("Without a connection");
const WAYS: Choice[] = [
  { id: "enable", name: "Enable Banking", group: FETCHES, mark: WAY_MARKS.enable },
  { id: "fints", name: "FinTS", group: FETCHES, mark: WAY_MARKS.fints },
  ...ROUTES.map((r): Choice => ({ id: r.id, name: r.name, group: LANDS, mark: WAY_MARKS[r.id] })),
  { id: "wallet", name: "Wallet", group: COINS, mark: bankTile("Bitcoin-Adresse")! },
  { id: "exchange", name: t("Exchange"), group: COINS, mark: "IconTrend" },
  { id: "file", name: t("Bank statement"), group: ALONE, mark: "IconFileSheet" },
  { id: "hand", name: t("By hand"), group: ALONE, mark: "IconPencil" },
];
/** How a bank is reached, as it reads within a sentence and by itself. */
const VIA: Record<BankWay, [within: string, alone: string]> = {
  enable: ["Enable Banking", "Enable Banking"], fints: ["FinTS", "FinTS"], api: [t("an API key"), t("API key")], address: [t("the public address"), t("Public address")],
  simplefin: ["SimpleFIN", "SimpleFIN"], lunchflow: ["Lunch Flow", "Lunch Flow"], snaptrade: ["SnapTrade", "SnapTrade"], akahu: ["Akahu", "Akahu"], pluggy: ["Pluggy", "Pluggy"], up: [t("the token from Up"), t("Token from Up")], monobank: [t("the token from Monobank"), t("Token from Monobank")],
};
/** An exchange is named by itself and always reached with a key. */
const viaOf = (b: Bank) => VIA[b.via as BankWay] ?? VIA.api;

/** Without its access a bank has to be picked again. The server knows it by its accounts and adds nothing twice. */
const LOST = ["access_missing", "enable_missing"];

/** From the tile to the finished account. The first start walks through the same steps. With `bank` it renews the access of one that is here, with `landed` it goes on where the bank has sent the user back. */
export function ConnectSteps(props: { done: (name: string) => void; frame: (p: Accessor<FrameParts>) => JSX.Element; first?: string; bank?: string; landed?: Landed }) {
  const [at, setAt] = createSignal<{ way?: string; file?: string; name?: string; sharing?: boolean }>(untrack(() => ({ way: props.first, name: props.landed?.bank, sharing: !keptByHand().length })));
  const since = untrack(() => props.landed?.known ?? newest());
  let gone = false;
  /** What was connected while there are still questions about it. */
  let asking: string | undefined;
  const told = (name: string) => say(t("{name} is connected.", { name: named(name) }));
  onCleanup(() => {
    gone = true;
    if (asking) told(asking);
  });
  const bank = untrack(() => props.bank);
  const lost = LOST.includes(state.banks.find((b) => b.name === bank)?.trouble ?? "");
  const share = (name: string) => (others().length && fresh(since).length ? setAt({ name, sharing: true }) : props.done(name));
  const way: Way = {
    bank,
    back: () => (bank ? close() : setAt({})),
    done: (name) => (gone ? told(name) : brought(since).length ? setAt({ name }) : share(name)),
  };
  const byStatement = (file: string) => setAt({ way: "file", file });
  return props.frame(walk(at, ({ way: id, file, name, sharing }) => {
    if (name) {
      asking = name;
      const done = () => { asking = undefined; props.done(name); };
      return sharing ? whoSees(name, since, done) : whichAccount(name, since, () => (others().length ? setAt({ name, sharing: true }) : done()));
    }
    const route = ROUTES.find((r) => r.id === id);
    if (route) return byRoute(route, way);
    switch (id) {
      case undefined: {
        const parts = { title: t("Add an account"), body: <Tiles groups={[FETCHES, LANDS, COINS, ALONE]} items={WAYS} onPick={(way) => setAt({ way })} /> };
        return () => parts;
      }
      case "enable": return bank && !lost ? renewEnable(way, bank) : byEnable(way, byStatement);
      case "fints": return byFints(way, byStatement);
      case "wallet": return byAddress(way);
      case "file": return byFile(way, file);
      case "hand": return byHand({ ...way, done: (name) => (gone ? told(name) : props.done(name)) });
      default: return byExchange(way, EXCHANGES.find((e) => e.id === id));
    }
  }));
}
export const connected = (name: string) => { close(); say(t("{name} is connected.", { name: named(name) })); go("vermoegen"); };

/** Tells how it went at the bank, each time once. The first start does that in its own steps. */
let told: object;
createRoot(() => createEffect(on([() => state.stage, cameBack], ([stage, now]) => {
  if (stage !== "ready" || now === told) return;
  told = now;
  if (now.trouble) say(sentence(now.trouble));
  else if (state.categories.length && allowed()) {
    const asks = landed();
    if (asks) {
      nav.replaced = true;
      location.replace("#/vermoegen");
      open({ kind: "connect", landed: asks });
    } else connected(allowed()!);
  }
})));

async function cut(b: Bank) {
  if (await tell({ do: "dropBank", name: b.name })) { say(t("{bank} is disconnected. The transactions stay here.", { bank: named(b.name) })); return true; }
}
/** A public address needs no access, so there is nothing to renew. */
const mayRenew = (b: Bank) => b.via !== "address" && (isCut(b) || !!soon(b));
const wayGlyph = (b: Bank) => <Glyph name={b.via === "enable" ? "IconBank" : b.via === "fints" ? "IconLink" : "IconBitcoin"} size={32} />;
const markOf = (b: Bank): TileMark | JSX.Element => exchangeMark(b.name) ?? bankTile(b.name) ?? ({ ...WAY_MARKS, monobank: MONO } as Record<string, TileMark | undefined>)[b.via] ?? wayGlyph(b);

export function BankRow(props: { bank: Bank }) {
  const { test, run } = useTest(t("All good"));
  const n = () => accountsAt(props.bank.name).length;
  const status = () => {
    const b = props.bank;
    if (b.trouble) return sentence(b.trouble);
    const values = { way: viaOf(b)[0], when: fetched(b) };
    return b.loading
      ? plural(n(), "1 account via {way}, older transactions are still coming in", "{n} accounts via {way}, older transactions are still coming in", values)
      : plural(n(), "1 account via {way}, last update {when}", "{n} accounts via {way}, last update {when}", values);
  };
  return (
    <ConnectionRow
      name={named(props.bank.name)} mark={markOf(props.bank)} stateText={STATES}
      state={isCut(props.bank) ? "fail" : soon(props.bank) || props.bank.trouble ? "warn" : "ok"} stateLabel={isCut(props.bank) ? undefined : (soon(props.bank) ?? (props.bank.trouble ? t("Not working") : undefined))}
      status={status()}
      text={{ ...BUTTONS, edit: t("Details") }}
      actions={[{ id: "fetch", label: t("Update"), labelKey: null, glyph: <Glyph name="IconRefresh" />, ...test(), onClick: () => void run(() => fetchNow(props.bank.name)) }]}
      onEdit={() => open({ kind: "bank", id: props.bank.name })} onRemove={() => cut(props.bank)} removeAsk={REMOVE_ASK}
    />
  );
}

export function BankSheet(props: { name: string }) {
  const bank = () => state.banks.find((b) => b.name === props.name);
  closeWithout(bank);
  return <Show when={bank()}>{(b) => <BankDetails bank={b()} />}</Show>;
}
function BankDetails(props: { bank: Bank }) {
  const { busy, run } = useBusy();
  const facts = (): [string, JSX.Element][] => [
    [t("Last update"), fetched(props.bank)], [t("Connected via"), viaOf(props.bank)[1]],
    ...(props.bank.until ? [[t("Access allowed until"), farDay(props.bank.until)] as [string, JSX.Element]] : []), [t("Accounts"), accountsAt(props.bank.name).map((a) => named(a.name)).join(", ")],
  ];
  const drop = () => run(async () => { if (await cut(props.bank)) close(); });
  return (
    <SheetFrame title={named(props.bank.name)} foot={(
      <>
        <Action label={t("Disconnect")} ask={t("Really disconnect?")} glyph="IconUnlink" class="away" disabled={busy()} onClick={() => void drop()} />
        <Shut />
        <Action label={t("Update")} glyph="IconRefresh" disabled={busy()} onClick={() => void run(() => fetchNow(props.bank.name))} />
      </>
    )}>
      <Facts list={facts()} />
      <div class="stack">
        <Show when={props.bank.trouble}>{(code) => <p class="note warn">{sentence(code())}</p>}</Show>
        <Show when={props.bank.loading}><p class="note">{t("Older transactions are still coming in. That can take a while.")}</p></Show>
        <Show when={mayRenew(props.bank)}><Action label={t("Renew access")} glyph="IconRetry" main wide onClick={() => open({ kind: "connect", way: props.bank.via, bank: props.bank.name })} /></Show>
      </div>
    </SheetFrame>
  );
}
