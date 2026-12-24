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
import { sentence } from "./refusals.ts";
import { send, state } from "./state.ts";
import { attempt, close, closeWithout, open, say, tell } from "./store.ts";
import { STATES, SURE, buttons, useSure, useTest } from "./sure.ts";
import { Tiles, type Choice } from "./tiles.tsx";
import { Action, Facts, SheetFrame, go, type FrameParts } from "./ui.tsx";
import { walk, type Way } from "./way.tsx";
import { WAY_MARKS } from "./way-marks.ts";
import { ROUTES } from "./ways.ts";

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

/** From the tile to the finished account. The first start walks through the same steps. With `bank` it renews the access of one that is here. */
export function ConnectSteps(props: { done: (name: string) => void; frame: (p: Accessor<FrameParts>) => JSX.Element; first?: string; bank?: string }) {
  const [at, setAt] = createSignal<{ way?: string; file?: string }>({ way: untrack(() => props.first) });
  let gone = false;
  onCleanup(() => { gone = true; });
  const bank = untrack(() => props.bank);
  const lost = LOST.includes(state.banks.find((b) => b.name === bank)?.trouble ?? "");
  const way: Way = {
    bank,
    back: () => (bank ? close() : setAt({})),
    done: (name) => (gone ? say(`${name} ist dabei.`) : props.done(name)),
  };
  const byStatement = (file: string) => setAt({ way: "file", file });
  return props.frame(walk(at, ({ way: id, file }) => {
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
      case "hand": return byHand(way);
      default: return byExchange(way, EXCHANGES.find((e) => e.id === id));
    }
  }));
}
export const connected = (name: string) => { close(); say(`${name} ist dabei.`); go("vermoegen"); };

/** Tells how it went at the bank. The first start does that in its own steps. */
if (cameBack.bank || cameBack.trouble)
  createRoot((dispose) => createEffect(() => {
    if (state.stage !== "ready") return;
    if (cameBack.trouble) say(sentence(cameBack.trouble));
    else if (state.categories.length) connected(cameBack.bank!);
    dispose();
  }));

const fetchNow = (b: Bank) => attempt(send(`banks/${encodeURIComponent(b.name)}/fetch`, {}).then(() => { say("Alles auf dem neuesten Stand."); return true; }));
async function cut(b: Bank) {
  if (await tell({ do: "dropBank", name: b.name })) { say(`${b.name} ist getrennt. Die Buchungen bleiben da.`); return true; }
}
/** A public address needs no access, so there is nothing to renew. */
const mayRenew = (b: Bank) => b.via !== "address" && (isCut(b) || !!soon(b));
const accountsOf = (b: Bank) => state.accounts.filter((a) => a.bank === b.name && !a.archived);
const wayGlyph = (b: Bank) => <Glyph name={b.via === "enable" ? "IconBank" : b.via === "fints" ? "IconLink" : "IconBitcoin"} size={32} />;
const markOf = (b: Bank): TileMark | JSX.Element => exchangeMark(b.name) ?? bankTile(b.name) ?? (WAY_MARKS as Record<string, TileMark | undefined>)[b.via] ?? wayGlyph(b);

export function BankRow(props: { bank: Bank }) {
  const { test, run } = useTest("Alles gut");
  const { sure, press } = useSure(() => void cut(props.bank));
  const n = () => accountsOf(props.bank).length;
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
      actions={[{ id: "fetch", label: "Abrufen", labelKey: null, glyph: <Glyph name="IconRefresh" />, ...test(), onClick: () => void run(() => fetchNow(props.bank)) }]}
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
    ...(props.bank.until ? [["Zugriff erlaubt bis", farDay(props.bank.until)] as [string, JSX.Element]] : []), ["Konten", accountsOf(props.bank).map((a) => a.name).join(", ")],
  ];
  const drop = () => run(async () => { if (await cut(props.bank)) close(); });
  return (
    <SheetFrame title={props.bank.name}>
      <Facts list={facts()} />
      <div class="stack">
        <Show when={props.bank.trouble}>{(code) => <p class="note warn">{sentence(code())}</p>}</Show>
        <Show when={props.bank.loading}><p class="note">Ältere Buchungen kommen noch, das kann ein paar Minuten dauern.</p></Show>
        <Show when={mayRenew(props.bank)}><Action label="Zugriff erneuern" glyph="IconRetry" main wide onClick={() => open({ kind: "connect", way: props.bank.via, bank: props.bank.name })} /></Show>
        <Action label="Jetzt abrufen" glyph="IconRefresh" wide disabled={busy()} onClick={() => void run(() => fetchNow(props.bank))} />
        <Action label="Verbindung trennen" ask="Wirklich trennen?" glyph="IconUnlink" wide disabled={busy()} onClick={() => void drop()} />
      </div>
    </SheetFrame>
  );
}
