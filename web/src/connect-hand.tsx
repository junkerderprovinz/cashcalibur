import { Show, createSignal } from "solid-js";
import { ACCOUNT_PICTURES, guessAccount } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { ArtGrid } from "./categories.tsx";
import { AMOUNT, DAY, NAME, PURPOSE, askColumns, type Columns, type Table } from "./columns.tsx";
import type { Art } from "./data.ts";
import { Field, SymbolButton, euroInput } from "./fields.tsx";
import { currencySign, toNumber } from "./format.ts";
import { pickFile } from "./pick-file.ts";
import { state, sync } from "./state.ts";
import { attempt, tell } from "./store.ts";
import { Action, steps } from "./ui.tsx";
import { forwardFoot, walk, type Way } from "./way.tsx";
import { ask } from "./wire.ts";

export function byHand(way: Way) {
  const [name, setName] = createSignal("");
  const [balance, setBalance] = createSignal("");
  const [art, setArt] = createSignal<Art>();
  const [choosing, setChoosing] = createSignal(false);
  const { busy, run } = useBusy();
  const shown = () => art() ?? guessAccount(name());
  const amount = () => toNumber(balance());
  const toForm = () => setChoosing(false);
  const go = () => run(async () => { if (await tell({ do: "addAccount", name: name().trim(), balance: amount(), art: shown() })) way.done(name().trim()); });
  return steps(choosing, (choose) => choose
    ? { title: "Bild wählen", back: toForm, body: <ArtGrid from={ACCOUNT_PICTURES} hint="Zum Beispiel Sparschwein" value={shown()} onPick={(x) => { setArt(x); toForm(); }} />, foot: <Action label="Zurück" glyph="IconBack" onClick={toForm} /> }
    : {
      title: "Konto von Hand", back: way.back,
      body: (
        <div class="stack">
          <SymbolButton art={shown()} onClick={() => setChoosing(true)} />
          <Field label="Name" hint="Name, etwa Bargeld oder Sparbuch" value={name()} onChange={setName} />
          <Field label="Was jetzt drauf ist" hint={`Was jetzt drauf ist, in ${currencySign()}`} value={balance()} onChange={setBalance} clean={euroInput} number />
        </div>
      ),
      foot: forwardFoot(way.back, "Anlegen", "IconCheck", () => void go(), () => busy() || !name().trim() || Number.isNaN(amount())),
    });
}

/** `account` is the one the statement belongs to, where its IBAN is known here. */
interface Look { count: number; account: string | null; unclear?: Table }
const FILES = ".csv,.ofx,.qfx,.qif,.sta,.mt940,.xml,.camt,.txt";
/** The server wants to hear of the columns as a list of places. */
const inOrder = (c: Columns) => [c.day, c.amount, c.name, c.purpose ?? ""].join();

export function byFile(way: Way, bank = "") {
  const [file, setFile] = createSignal<File>();
  const [name, setName] = createSignal(bank);
  const [table, setTable] = createSignal<Table>();
  let columns = "";
  const { busy, run } = useBusy();
  const look = (picked: File) => run(async () => {
    const found = await attempt(ask<Look>("POST", `import/look${columns && `?columns=${columns}`}`, picked));
    if (!found) return;
    setFile(picked);
    setTable(found.unclear);
    const known = state.accounts.find((a) => a.id === found.account);
    setName(known?.name ?? bank);
  });
  const choose = async () => {
    const picked = await pickFile(FILES);
    if (!picked) return;
    columns = "";
    await look(picked);
  };
  const go = () => run(async () => {
    const called = name().trim();
    const known = state.accounts.find((a) => a.name === called);
    const query = new URLSearchParams({ ...(known ? { account: known.id } : { name: called }), ...(columns && { columns }) });
    const done = await attempt(ask<{ account: string }>("POST", `import?${query}`, file()));
    if (!done) return;
    await sync();
    // The IBAN in the file decides, whatever name was typed.
    way.done(state.accounts.find((a) => a.id === done.account)?.name ?? called);
  });
  return walk(table, (unclear) => {
    if (unclear) return askColumns({ table: unclear, roles: [DAY, AMOUNT, NAME, PURPOSE], busy, back: () => { setFile(); setTable(); }, done: (picked) => { columns = inOrder(picked); void look(file()!); } });
    const parts = {
      title: "Kontoauszug einlesen", back: way.back,
      body: (
        <div class="stack">
          <p class="said">Das geht mit jeder Bank, auch wenn sie oben nicht dabei ist: als CSV, OFX, QIF, MT940 oder CAMT. Was schon da ist, kommt nicht doppelt.</p>
          <Action label={file()?.name ?? "Datei wählen"} glyph={file() ? "IconCheck" : "IconUpload"} wide disabled={busy()} onClick={() => void choose()} />
          <Show when={file()}><Field label="Name des Kontos" value={name()} onChange={setName} /></Show>
        </div>
      ),
      foot: forwardFoot(way.back, "Einlesen", "IconImport", () => void go(), () => busy() || !file() || !name().trim()),
    };
    return () => parts;
  });
}
