import { Select } from "@glimstone/solid/Select";
import { For, Show, createSignal } from "solid-js";
import { confirmed } from "./access.ts";
import { destination, takers } from "./arrival.ts";
import { ACCOUNT_PICTURES, AccountTile, guessAccount, isPictured } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { ArtGrid } from "./categories.tsx";
import { AMOUNT, DAY, NAME, PURPOSE, askColumns, type Columns, type Table } from "./columns.tsx";
import type { Account, Art, Sort } from "./data.ts";
import { Field, SymbolButton, euroInput } from "./fields.tsx";
import { currencySign, money, toNumber } from "./format.ts";
import { named, t } from "./i18n.ts";
import { SEEING, Seers, ShareRow, turned } from "./people.tsx";
import { heldBy } from "./persons.ts";
import { pickFile } from "./pick-file.ts";
import { sentence } from "./refusals.ts";
import { RUNS, SORTS, guessSort } from "./sorts.ts";
import { act, state, sync } from "./state.ts";
import { contents, type Contents } from "./statement.ts";
import { attempt, say, worthOf } from "./store.ts";
import { Action, Row, steps } from "./ui.tsx";
import { forwardFoot, walk, type Way } from "./way.tsx";
import { ask } from "./wire.ts";

const CHOICE = RUNS.map(([heading, sorts]) => ({ heading, entries: sorts.map((value) => ({ value, label: SORTS[value].name })) }));
export const SortPick = (props: { value: Sort; onChange: (sort: Sort) => void }) => <Select label={t("Type of account")} hideLabel width="fill" groups={CHOICE} value={props.value} onChange={props.onChange} />;

export function byHand(way: Way) {
  const [name, setName] = createSignal("");
  const [balance, setBalance] = createSignal("");
  const [art, setArt] = createSignal<Art>();
  const [said, setSaid] = createSignal<Sort>();
  const [shared, setShared] = createSignal<string[]>([]);
  const [step, setStep] = createSignal<"form" | "art" | "share">("form");
  const { busy, run } = useBusy();
  const sort = () => said() ?? guessSort(name()) ?? "bargeld";
  const shown = () => art() ?? (said() ? undefined : guessAccount(name())) ?? SORTS[sort()].art;
  const account = () => ({ name: name().trim(), bank: null, kind: "giro" as const, sort: sort(), art: shown() });
  const amount = () => toNumber(balance());
  const toForm = () => setStep("form");
  const go = () => run(async () => { if (await attempt(confirmed(() => act({ do: "addAccount", name: name().trim(), balance: amount(), sort: sort(), art: shown(), shared: shared() })))) way.done(name().trim()); });
  const back = () => <Action label={t("Back")} glyph="IconBack" onClick={toForm} />;
  return steps(step, (at) => at === "art"
    ? { title: t("Choose a picture"), back: toForm, body: <ArtGrid from={ACCOUNT_PICTURES} hint={t("For example piggy bank")} value={shown()} onPick={(x) => { setArt(x); toForm(); }} />, foot: back() }
    : at === "share"
    ? { title: t("Share|an account"), back: toForm, hint: SEEING, body: <div class="stack"><Seers value={shared()} onTurn={(person) => setShared(turned(shared(), person))} /></div>, foot: back() }
    : {
      title: t("Account by hand"), back: way.back,
      body: (
        <div class="stack">
          <SymbolButton art={shown()} tile={isPictured(account()) ? undefined : <AccountTile a={account()} />} onClick={() => setStep("art")} />
          <Field label={t("Name")} hint={t("Name, such as Cash or Savings")} value={name()} onChange={setName} />
          <SortPick value={sort()} onChange={setSaid} />
          <Field label={t("What's in it now")} hint={t("What's in it now, in {currency}", { currency: currencySign() })} value={balance()} onChange={setBalance} clean={euroInput} number />
          <ShareRow value={shared()} onClick={() => setStep("share")} />
        </div>
      ),
      foot: forwardFoot(way.back, t("Create"), "IconCheck", () => void go(), () => busy() || !name().trim() || Number.isNaN(amount())),
    });
}

/** `account` is the one the statement belongs to, where its IBAN is known here. */
interface Look extends Contents { account: string | null; unclear?: Table }
/** What the server takes. It hangs up on more, and the browser then never sees why. */
const LARGEST = 20 * 2 ** 20;
const FILES = ".csv,.ofx,.qfx,.qif,.sta,.mt940,.xml,.camt,.txt";
/** The server wants to hear of the columns as a list of places. */
const inOrder = (c: Columns) => [c.day, c.amount, c.name, c.purpose ?? ""].join();

export function byFile(way: Way, bank = "") {
  const [file, setFile] = createSignal<File>();
  const [name, setName] = createSignal(bank);
  const [chosen, setChosen] = createSignal<string>();
  const [table, setTable] = createSignal<Table>();
  const [found, setFound] = createSignal<Contents>();
  let columns = "";
  const { busy, run } = useBusy();
  const to = () => destination(name().trim(), chosen());
  const goesTo = (a: Account) => { const there = to(); return "account" in there && there.account === a.id; };
  const pick = (a?: Account) => { setChosen(a?.id); setName(a ? named(a.name) : bank); };
  const look = (picked: File) => run(async () => {
    const seen = await attempt(ask<Look>("POST", `import/look${columns && `?columns=${columns}`}`, picked));
    if (!seen) return;
    setFile(picked);
    setFound(seen.unclear ? undefined : seen);
    setTable(seen.unclear);
    pick(state.accounts.find((a) => a.id === seen.account));
  });
  const choose = async () => {
    const picked = await pickFile(FILES);
    if (!picked) return;
    if (picked.size > LARGEST) return say(sentence("file_too_large"));
    columns = "";
    await look(picked);
  };
  const go = () => run(async () => {
    const query = new URLSearchParams({ ...to(), ...(columns && { columns }) });
    const done = await attempt(ask<{ account: string }>("POST", `import?${query}`, file()));
    if (!done) return;
    await sync();
    // The IBAN in the file decides, whatever name was typed.
    way.done(state.accounts.find((a) => a.id === done.account)?.name ?? name().trim());
  });
  return walk(table, (unclear) => {
    if (unclear) return askColumns({ table: unclear, roles: [DAY, AMOUNT, NAME, PURPOSE], busy, back: () => { setFile(); setTable(); }, done: (picked) => { columns = inOrder(picked); void look(file()!); } });
    const parts = {
      title: t("Import a bank statement"), back: way.back,
      body: (
        <div class="stack">
          <p class="said">{t("This works with every bank, even one that isn't listed: as CSV, OFX, QIF, MT940 or CAMT. Anything already here won't be added twice.")}</p>
          <Show when={file() && found()}>{(seen) => <p class="said">{contents(seen())}</p>}</Show>
          <Action label={file()?.name ?? t("Choose a file")} glyph={file() ? "IconCheck" : "IconUpload"} wide disabled={busy()} onClick={() => void choose()} />
          <Show when={file()}>
            <Field label={t("Name of the account")} value={name()} onChange={(typed) => { setChosen(); setName(typed); }} />
            <Show when={takers().length}>
              <p class="from">{t("Or tap an account that is already here.")}</p>
              <div class="rows">
                <For each={takers()}>{(a) => <Row name={named(a.name)} sub={heldBy(a)} tile={<AccountTile a={a} />} value={money(worthOf(a))} plain picked={goesTo(a)} onClick={() => pick(a)} />}</For>
              </div>
            </Show>
          </Show>
        </div>
      ),
      foot: forwardFoot(way.back, t("Import|a statement"), "IconImport", () => void go(), () => busy() || !file() || !name().trim()),
    };
    return () => parts;
  });
}
