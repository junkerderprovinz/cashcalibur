import type { TileMark } from "@glimstone/core";
import { ConnectionRow } from "@glimstone/solid";
import { Show, createEffect, createRoot, createSignal, onCleanup, untrack, type Accessor, type JSX } from "solid-js";
import { bankTile } from "./bank-tile.tsx";
import { fetched, isCut, soon } from "./bank-times.ts";
import { useBusy } from "./busy.ts";
import { cameBack } from "./came-back.ts";
import { EXCHANGES, exchangeMark } from "./coins.tsx";
import { byEnable, renewEnable } from "./connect-enable.tsx";
import { byFints } from "./connect-fints.tsx";
import { byFile, byHand } from "./connect-hand.tsx";
import { byAddress, byExchange, byRoute } from "./connect-keys.tsx";
import type { Bank, BankWay } from "./data.ts";
import { farDay } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { others } from "./persons.ts";
import { sentence } from "./refusals.ts";
import { state, type Landed } from "./state.ts";
import { accountsAt, close, closeWithout, fetchNow, open, say, tell } from "./store.ts";
import { STATES, SURE, buttons, useSure, useTest } from "./sure.ts";
import { Tiles, type Choice } from "./tiles.tsx";
import { Action, Facts, SheetFrame, Shut, go, nav, type FrameParts } from "./ui.tsx";
import { walk, type Way } from "./way.tsx";
import { WAY_MARKS } from "./way-marks.ts";
import { ROUTES } from "./ways.ts";
import { whichAccount, whoSees } from "./which-account.tsx";
import { brought, byHand as keptByHand, fresh, newest } from "./whose.ts";

const FETCHES = "Ruft Buchungen selbst ab";
const LANDS = "Weitere Länder";
const COINS = "Krypto";
const ALONE = "Ohne Verbindung";
const WAYS: Choice[] = [
  { id: "enable", name: "Enable Banking", sub: "Banken in Europa", group: FETCHES, mark: WAY_MARKS.enable },
  { id: "fints", name: "FinTS", sub: "Ohne Umweg zur Bank", group: FETCHES, mark: WAY_MARKS.fints },
  ...ROUTES.map((r): Choice => ({ id: r.id, name: r.name, sub: r.where, group: LANDS, mark: WAY_MARKS[r.id] })),
  { id: "wallet", name: "Wallet", sub: "Über die Adresse", group: COINS, mark: bankTile("Bitcoin-Adresse")! },
  { id: "exchange", name: "Börse", sub: "Etwa Kraken", group: COINS, mark: exchangeMark("Kraken")! },
  { id: "file", name: "Datei", sub: "Kontoauszug", group: ALONE, mark: "IconFileSheet" },
  { id: "hand", name: "Von Hand", sub: "Etwa Bargeld", group: ALONE, mark: "IconPencil" },
];
const VIA: Record<BankWay, string> = { enable: "Enable Banking", fints: "FinTS", api: "einen API-Key", address: "die öffentliche Adresse", simplefin: "SimpleFIN", lunchflow: "Lunch Flow", snaptrade: "SnapTrade", akahu: "Akahu", pluggy: "Pluggy", up: "das Token von Up", monobank: "das Token von Monobank" };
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
  const told = (name: string) => say(`${name} ist dabei.`);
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
        const parts = { title: "Konto hinzufügen", body: <Tiles groups={[FETCHES, LANDS, COINS, ALONE]} items={WAYS} onPick={(way) => setAt({ way })} /> };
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
export const connected = (name: string) => { close(); say(`${name} ist dabei.`); go("vermoegen"); };

/** Where the bank has just sent the user back with an account there is something to ask about. */
export const landed = (): Landed | undefined => (cameBack.bank && cameBack.known !== null && (keptByHand().length || others().length) ? { bank: cameBack.bank, known: Number(cameBack.known) } : undefined);
/** Tells how it went at the bank. The first start does that in its own steps. */
if (cameBack.bank || cameBack.trouble)
  createRoot((dispose) => createEffect(() => {
    if (state.stage !== "ready") return;
    if (cameBack.trouble) say(sentence(cameBack.trouble));
    else if (state.categories.length) {
      const asks = landed();
      if (asks) {
        nav.replaced = true;
        location.replace("#/vermoegen");
        open({ kind: "connect", landed: asks });
      } else connected(cameBack.bank!);
    }
    dispose();
  }));

async function cut(b: Bank) {
  if (await tell({ do: "dropBank", name: b.name })) { say(`${b.name} ist getrennt. Die Buchungen bleiben da.`); return true; }
}
/** A public address needs no access, so there is nothing to renew. */
const mayRenew = (b: Bank) => b.via !== "address" && (isCut(b) || !!soon(b));
const wayGlyph = (b: Bank) => <Glyph name={b.via === "enable" ? "IconBank" : b.via === "fints" ? "IconLink" : "IconBitcoin"} size={32} />;
const markOf = (b: Bank): TileMark | JSX.Element => exchangeMark(b.name) ?? bankTile(b.name) ?? (WAY_MARKS as Record<string, TileMark | undefined>)[b.via] ?? wayGlyph(b);

export function BankRow(props: { bank: Bank }) {
  const { test, run } = useTest("Alles gut");
  const { sure, press } = useSure(() => void cut(props.bank));
  const n = () => accountsAt(props.bank.name).length;
  const status = () => {
    const b = props.bank;
    if (sure()) return SURE;
    if (b.trouble) return sentence(b.trouble);
    return `${n() === 1 ? "1 Konto" : `${n()} Konten`} über ${viaOf(b)}, ${b.loading ? "ältere Buchungen kommen noch" : `Stand ${fetched(b)}`}`;
  };
  return (
    <ConnectionRow
      name={props.bank.name} mark={markOf(props.bank)} stateText={STATES}
      state={isCut(props.bank) ? "fail" : soon(props.bank) || props.bank.trouble ? "warn" : "ok"} stateLabel={isCut(props.bank) ? undefined : (soon(props.bank) ?? (props.bank.trouble ? "Gestört" : undefined))}
      status={status()}
      text={{ ...buttons(sure()), edit: "Details" }} class={sure() ? "sure" : undefined}
      actions={[{ id: "fetch", label: "Abrufen", labelKey: null, glyph: <Glyph name="IconRefresh" />, ...test(), onClick: () => void run(() => fetchNow(props.bank.name)) }]}
      onEdit={() => open({ kind: "bank", id: props.bank.name })} onRemove={press}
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
    ["Zuletzt abgerufen", fetched(props.bank)], ["Verbunden über", viaOf(props.bank).replace(/^(einen|die|das) /, "").replace(/^ö/, "Ö")],
    ...(props.bank.until ? [["Zugriff erlaubt bis", farDay(props.bank.until)] as [string, JSX.Element]] : []), ["Konten", accountsAt(props.bank.name).map((a) => a.name).join(", ")],
  ];
  const drop = () => run(async () => { if (await cut(props.bank)) close(); });
  return (
    <SheetFrame title={props.bank.name} foot={(
      <>
        <Action label="Trennen" ask="Wirklich trennen?" glyph="IconUnlink" class="away" disabled={busy()} onClick={() => void drop()} />
        <Shut />
        <Action label="Abrufen" glyph="IconRefresh" disabled={busy()} onClick={() => void run(() => fetchNow(props.bank.name))} />
      </>
    )}>
      <Facts list={facts()} />
      <div class="stack">
        <Show when={props.bank.trouble}>{(code) => <p class="note warn">{sentence(code())}</p>}</Show>
        <Show when={props.bank.loading}><p class="note">Ältere Buchungen kommen noch. Das kann eine Weile dauern.</p></Show>
        <Show when={mayRenew(props.bank)}><Action label="Zugriff erneuern" glyph="IconRetry" main wide onClick={() => open({ kind: "connect", way: props.bank.via, bank: props.bank.name })} /></Show>
      </div>
    </SheetFrame>
  );
}
