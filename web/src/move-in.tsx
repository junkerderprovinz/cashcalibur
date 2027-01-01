import { For, Show, createSignal } from "solid-js";
import { APP_MARKS } from "./app-marks.ts";
import { arrived, goal, hints, takers, type Arriving } from "./arrival.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { CategoryPick } from "./categories.tsx";
import { AMOUNT, CATEGORY, DAY, NAME, askColumns, type Columns, type Table } from "./columns.tsx";
import { count, farMonth, money } from "./format.ts";
import { tap } from "./hints.ts";
import { locale, named, t } from "./i18n.ts";
import { heldBy } from "./persons.ts";
import { pickFile } from "./pick-file.ts";
import { send, state, type Place } from "./state.ts";
import { attempt, close, say, worthOf } from "./store.ts";
import { Tiles, type Choice } from "./tiles.tsx";
import { Action, CategoryTile, Facts, Row, SheetFrame, Tile, accountName, type FrameParts } from "./ui.tsx";
import { forwardFoot, walk } from "./way.tsx";
import { ask } from "./wire.ts";

const source = (id: keyof typeof APP_MARKS, name: string): Choice => ({ id, name, group: t("From an app"), mark: APP_MARKS[id] });
const APPS = [source("finanzguru", "Finanzguru"), source("wallet", "Wallet"), source("ynab", "YNAB"), source("moneymoney", "MoneyMoney"), source("outbank", "Outbank"), source("monarch", "Monarch"), source("securo", "Securo"), source("firefly", "Firefly III"), source("finanzblick", "finanzblick"), source("lexware", "FinanzManager"), source("moneymanager", "Money Manager"), source("monefy", "Monefy"), source("actual", "Actual Budget"), source("quicken", "Quicken"), source("banking4", "Banking4"), source("gnucash", "GnuCash"), source("onemoney", "1Money"), source("moneytracker", "Money Tracker"), source("cashew", "Cashew"), source("sure", "Sure"), source("ezbookkeeping", "ezBookkeeping")];
const FROM: Choice[] = [...APPS, { id: "tabelle", name: t("Spreadsheet"), group: t("From a file"), mark: "IconFileSheet" }];

/** How to get the file out of an app that does not simply save a CSV under its own name. */
const SAVE: Record<string, string> = {
  wallet: t("Save your transactions in Wallet by BudgetBakers as a CSV file, then choose it here."),
  lexware: t("Export your transactions in Lexware FinanzManager as a QIF file, then choose it here."),
  moneymanager: t("Save your transactions in Money Manager as an Excel file, then choose it here."),
  actual: t("Export your data in the settings of Actual Budget as a ZIP file, then choose it here."),
  quicken: t("Save your transactions in Quicken to a file with “File”, “File Export” and “QIF File”, then choose it here."),
  banking4: t("Export the transactions of one account in Banking4 as a SUPA file with “Werkzeuge” and “Datenexport”, then choose it here."),
  gnucash: t("Find the file in which GnuCash keeps your transactions, then choose it here."),
  onemoney: t("Export your transactions in 1Money as a CSV file, then choose it here."),
  moneytracker: t("Export your transactions in Money Tracker as an Excel file, then choose it here."),
  cashew: t("Save a file with “Export data file” in the settings of Cashew, then choose it here."),
  sure: t("Create a ZIP file under “Exports” in the settings of Sure, then choose it here."),
  ezbookkeeping: t("Export your data in ezBookkeeping as a CSV file, then choose it here."),
};
/** Phones gray out files whose ending they do not know, and those of GnuCash may have none. */
const ANY_FILE = new Set(["banking4", "gnucash", "cashew"]);
const NEW = t("A new account");
/** What a file holds and where the server would put it. Without a booking there is no first and last day. */
interface Look { count: number; known: number; from: string | null; to: string | null; undated: number; trades: number; accounts: Arriving[]; categories: { group: string; name: string; count: number; place: Place | null }[] }

export function MoveInWindow() {
  const [from, setFrom] = createSignal<string>();
  const [step, setStep] = createSignal<"file" | "columns" | "map" | "account" | number>("file");
  const [file, setFile] = createSignal<File>();
  const [table, setTable] = createSignal<Table>();
  const [columns, setColumns] = createSignal<Columns>();
  const [found, setFound] = createSignal<Look>();
  /** Where the bookings go that name no account. Empty stands for a new one. */
  const [to, setTo] = createSignal<string>();
  const { busy, run } = useBusy();
  const app = () => FROM.find((a) => a.id === from())!;
  const toTiles = () => { setFrom(); setStep("file"); };
  const toFile = () => setStep("file");

  /** The server reads a form in order and wants to know the choices before the file. */
  const form = (choices: object) => {
    const f = new FormData();
    f.append("choices", JSON.stringify({ columns: columns(), accounts: to() === undefined ? [] : [{ name: "", to: to() || null }], ...choices }));
    f.append("file", file()!);
    return f;
  };
  const places = () => found()?.categories.map(({ group, name, place }) => ({ group, name, place }));
  const look = () => run(async () => {
    const seen = await attempt(ask<Look | { unclear: Table }>("POST", `move-in/look?from=${from()}`, form({ places: places() })));
    if (!seen) return;
    if ("unclear" in seen) {
      setTable(seen.unclear);
      setStep("columns");
    } else {
      setFound(seen);
      setStep("map");
    }
  });
  const choose = async () => {
    const picked = await pickFile(ANY_FILE.has(from()!) ? "" : ".csv,.tsv,.txt,.xlsx,.xls,.ods,.zip,.qif");
    if (!picked) return;
    setFile(picked);
    setColumns();
    setTo();
    setFound();
    await look();
  };
  const take = () => run(async () => {
    const done = await attempt(send<{ added: number }>(`move-in?from=${from()}`, form({ places: places() })));
    if (!done) return;
    close();
    say(arrived(done.added, found()!.accounts, app().name));
  });

  const chooseFile = (): FrameParts => ({
    title: app().name, back: toTiles,
    hint: t("Before anything is added, you'll see what goes where. Anything already here won't be added twice."),
    body: (
      <div class="stack">
        <p class="said">{from() === "tabelle" ? t("The spreadsheet from Excel, LibreOffice or a CSV file needs at least a date, a name and an amount. Anything else is welcome, but not needed.") : SAVE[from()!] ?? t("Save your transactions in {app} as a CSV file, then choose it here.", { app: app().name })}</p>
        <Action label={t("Choose a file")} glyph="IconUpload" main wide disabled={busy()} onClick={() => void choose()} />
      </div>
    ),
    foot: <Action label={t("Back")} glyph="IconBack" onClick={toTiles} />,
  });
  const map = (): FrameParts => {
    const { count: all, known, from: first, to, accounts, categories } = found()!;
    const nameless = accounts.length === 1 && !accounts[0].name;
    const chosen = accounts[0]?.account;
    const period = (begin: string, end: string) => (begin === end ? farMonth(end) : t("{start} to {end}", { start: farMonth(begin), end: end >= state.today.slice(0, 7) ? t("today") : farMonth(end) }));
    return {
      title: t("Does this look right?"), back: toFile,
      body: (
        <div class="stack">
          <Facts list={[[t("Transactions"), known ? t("{n}, {known} already here", { n: all.toLocaleString(locale), known: known.toLocaleString(locale) }) : all.toLocaleString(locale)], [t("Accounts"), accounts.length], ...(nameless ? [[t("Account"), chosen ? named(accountName(chosen)) : NEW, () => setStep("account")] as [string, string, () => void]] : []), ...(first && to ? [[t("Period"), period(first.slice(0, 7), to.slice(0, 7))] as [string, string]] : [])]} />
          <Show when={hints(found()!, state.accounts)}>{(said) => <p class="from">{said()}</p>}</Show>
          <Show when={!nameless}>
            <div class="rows">
              <For each={accounts}>{(a) => { const here = state.accounts.find((x) => x.id === a.account); return <Row name={a.name || t("No account name")} sub={goal(a)} tile={here ? <AccountTile a={here} /> : <Tile glyph="IconAdd" />} under={a.count ? count(a.count) : undefined} />; }}</For>
            </div>
          </Show>
          <Show when={categories.length}><p class="from">{t("The name from the file is on the left. {tap} a row if it belongs somewhere else.", { tap: tap() })}</p></Show>
          <div class="rows">
            <For each={categories}>{({ name, count: n, place }, i) => <Row name={name} sub={place ? t("to {account}", { account: named(place.sub ?? place.category) }) : t("stays without a category")} ask={!place} tile={<CategoryTile name={place?.category ?? null} sub={place?.sub} />} under={count(n)} onClick={() => setStep(i())} />}</For>
          </div>
        </div>
      ),
      foot: forwardFoot(toFile, t("Apply"), "IconImport", () => void take(), busy),
    };
  };
  const account = (): FrameParts => {
    const back = () => setStep("map");
    const now = found()!.accounts[0].account;
    const put = async (id: string) => {
      if (busy()) return;
      const before = to();
      setTo(id);
      await look();
      if (step() === "account") setTo(before);
    };
    return {
      title: t("Where should the transactions go?"), back,
      body: (
        <div class="rows">
          <Row name={NEW} tile={<Tile glyph="IconAdd" />} plain picked={!now} onClick={() => void put("")} />
          <For each={takers()}>{(a) => <Row name={named(a.name)} sub={heldBy(a)} tile={<AccountTile a={a} />} value={money(worthOf(a))} plain picked={a.id === now} onClick={() => void put(a.id)} />}</For>
        </div>
      ),
      foot: <Action label={t("Back")} glyph="IconBack" onClick={back} />,
    };
  };
  const place = (at: number): FrameParts => {
    const { categories } = found()!;
    const back = () => setStep("map");
    const put = (p: Place) => { setFound({ ...found()!, categories: categories.with(at, { ...categories[at], place: p }) }); back(); };
    return { title: t("Where should “{name}” go?", { name: categories[at].name }), back, body: <CategoryPick value={categories[at].place} onPick={put} />, foot: <Action label={t("Back")} glyph="IconBack" onClick={back} /> };
  };
  const parts = walk(() => (from() ? step() : undefined), (now) => {
    if (now === "columns") return askColumns({ table: table()!, roles: [DAY, NAME, AMOUNT, CATEGORY], busy, back: toFile, done: (picked) => { setColumns(picked); void look(); } });
    const drawn = now === undefined ? { title: t("Where are you moving from?"), body: <Tiles groups={[t("From an app"), t("From a file")]} items={FROM} onPick={setFrom} /> } : now === "file" ? chooseFile() : now === "map" ? map() : now === "account" ? account() : place(now);
    return () => drawn;
  });
  return <SheetFrame steady title={parts().title!} hint={parts().hint} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
