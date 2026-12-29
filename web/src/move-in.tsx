import { For, Show, createSignal } from "solid-js";
import { APP_MARKS } from "./app-marks.ts";
import { arrived, goal, hints, takers, type Arriving } from "./arrival.ts";
import { AccountTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { CategoryPick } from "./categories.tsx";
import { AMOUNT, CATEGORY, DAY, NAME, askColumns, type Columns, type Table } from "./columns.tsx";
import { count, farMonth, money } from "./format.ts";
import { tap } from "./hints.ts";
import { heldBy } from "./persons.ts";
import { pickFile } from "./pick-file.ts";
import { send, state, type Place } from "./state.ts";
import { attempt, close, say, worthOf } from "./store.ts";
import { Tiles, type Choice } from "./tiles.tsx";
import { Action, CategoryTile, Facts, Row, SheetFrame, Tile, accountName, type FrameParts } from "./ui.tsx";
import { forwardFoot, walk } from "./way.tsx";
import { ask } from "./wire.ts";

const source = (id: keyof typeof APP_MARKS, name: string): Choice => ({ id, name, group: "Aus einer App", mark: APP_MARKS[id] });
const APPS = [source("finanzguru", "Finanzguru"), source("wallet", "Wallet"), source("ynab", "YNAB"), source("moneymoney", "MoneyMoney"), source("outbank", "Outbank"), source("monarch", "Monarch"), source("securo", "Securo"), source("firefly", "Firefly III"), source("finanzblick", "finanzblick"), source("lexware", "FinanzManager"), source("moneymanager", "Money Manager"), source("monefy", "Monefy"), source("actual", "Actual Budget"), source("quicken", "Quicken"), source("banking4", "Banking4"), source("gnucash", "GnuCash"), source("onemoney", "1Money"), source("moneytracker", "Money Tracker"), source("cashew", "Cashew"), source("sure", "Sure"), source("ezbookkeeping", "ezBookkeeping")];
const FROM: Choice[] = [...APPS, { id: "tabelle", name: "Tabelle", group: "Aus einer Datei", mark: "IconFileSheet" }];

/** How to get the file out of an app that does not simply save a CSV under its own name. */
const SAVE: Record<string, string> = {
  wallet: "Speicher deine Buchungen in Wallet von BudgetBakers als CSV-Datei",
  lexware: "Exportier deine Buchungen in Lexware FinanzManager als QIF-Datei",
  moneymanager: "Speicher deine Buchungen in Money Manager als Excel-Datei",
  actual: "Exportier deine Daten in den Einstellungen von Actual Budget als ZIP-Datei",
  quicken: "Speicher deine Buchungen in Quicken über „File“, „File Export“ und „QIF File“ als Datei",
  banking4: "Exportier die Buchungen eines Kontos in Banking4 über „Werkzeuge“ und „Datenexport“ als SUPA-Datei",
  gnucash: "Such die Datei, in der GnuCash deine Buchungen speichert,",
  onemoney: "Exportier deine Buchungen in 1Money als CSV-Datei",
  moneytracker: "Exportier deine Buchungen in Money Tracker als Excel-Datei",
  cashew: "Speicher in den Einstellungen von Cashew über „Datendatei exportieren“ eine Datei",
  sure: "Erstell in den Einstellungen von Sure unter „Exporte“ eine ZIP-Datei",
  ezbookkeeping: "Exportier deine Daten in ezBookkeeping als CSV-Datei",
};
/** Phones gray out files whose ending they do not know, and those of GnuCash may have none. */
const ANY_FILE = new Set(["banking4", "gnucash", "cashew"]);
const NEW = "Ein neues Konto";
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
    const picked = await pickFile(ANY_FILE.has(from()!) ? "" : ".csv,.tsv,.txt,.xlsx,.xls,.zip,.qif");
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
    hint: "Bevor etwas übernommen wird, siehst du, was wohin kommt. Was schon da ist, kommt nicht doppelt.",
    body: (
      <div class="stack">
        <p class="said">{from() === "tabelle" ? "Die Tabelle aus Excel oder als CSV-Datei braucht mindestens Datum, Name und Betrag. Alles andere ist willkommen, aber nicht nötig." : `${SAVE[from()!] ?? `Speicher deine Buchungen in ${app().name} als CSV-Datei`} und wähl sie dann hier aus.`}</p>
        <Action label="Datei wählen" glyph="IconUpload" main wide disabled={busy()} onClick={() => void choose()} />
      </div>
    ),
    foot: <Action label="Zurück" glyph="IconBack" onClick={toTiles} />,
  });
  const map = (): FrameParts => {
    const { count: all, known, from: first, to, accounts, categories } = found()!;
    const nameless = accounts.length === 1 && !accounts[0].name;
    const chosen = accounts[0]?.account;
    const period = (begin: string, end: string) => (begin === end ? farMonth(end) : `${farMonth(begin)} bis ${end >= state.today.slice(0, 7) ? "heute" : farMonth(end)}`);
    return {
      title: "Passt das so?", back: toFile,
      body: (
        <div class="stack">
          <Facts list={[["Buchungen", `${all.toLocaleString("de-DE")}${known ? `, ${known.toLocaleString("de-DE")} schon da` : ""}`], ["Konten", accounts.length], ...(nameless ? [["Konto", chosen ? accountName(chosen) : NEW, () => setStep("account")] as [string, string, () => void]] : []), ...(first && to ? [["Zeitraum", period(first.slice(0, 7), to.slice(0, 7))] as [string, string]] : [])]} />
          <Show when={hints(found()!, state.accounts)}>{(said) => <p class="from">{said()}</p>}</Show>
          <Show when={!nameless}>
            <div class="rows">
              <For each={accounts}>{(a) => { const here = state.accounts.find((x) => x.id === a.account); return <Row name={a.name || "Ohne Kontoname"} sub={goal(a)} tile={here ? <AccountTile a={here} /> : <Tile glyph="IconAdd" />} under={a.count ? count(a.count) : undefined} />; }}</For>
            </div>
          </Show>
          <Show when={categories.length}><p class="from">Links steht der Name aus der Datei. {tap()} eine Zeile an, wenn sie woanders hingehört.</p></Show>
          <div class="rows">
            <For each={categories}>{({ name, count: n, place }, i) => <Row name={name} sub={place ? `zu ${place.sub ?? place.category}` : "bleibt ohne Kategorie"} ask={!place} tile={<CategoryTile name={place?.category ?? null} sub={place?.sub} />} under={count(n)} onClick={() => setStep(i())} />}</For>
          </div>
        </div>
      ),
      foot: forwardFoot(toFile, "Übernehmen", "IconImport", () => void take(), busy),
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
      title: "Wohin mit den Buchungen?", back,
      body: (
        <div class="rows">
          <Row name={NEW} tile={<Tile glyph="IconAdd" />} plain picked={!now} onClick={() => void put("")} />
          <For each={takers()}>{(a) => <Row name={a.name} sub={heldBy(a)} tile={<AccountTile a={a} />} value={money(worthOf(a))} plain picked={a.id === now} onClick={() => void put(a.id)} />}</For>
        </div>
      ),
      foot: <Action label="Zurück" glyph="IconBack" onClick={back} />,
    };
  };
  const place = (at: number): FrameParts => {
    const { categories } = found()!;
    const back = () => setStep("map");
    const put = (p: Place) => { setFound({ ...found()!, categories: categories.with(at, { ...categories[at], place: p }) }); back(); };
    return { title: `Wohin mit „${categories[at].name}“?`, back, body: <CategoryPick value={categories[at].place} onPick={put} />, foot: <Action label="Zurück" glyph="IconBack" onClick={back} /> };
  };
  const parts = walk(() => (from() ? step() : undefined), (now) => {
    if (now === "columns") return askColumns({ table: table()!, roles: [DAY, NAME, AMOUNT, CATEGORY], busy, back: toFile, done: (picked) => { setColumns(picked); void look(); } });
    const drawn = now === undefined ? { title: "Woher ziehst du um?", body: <Tiles groups={["Aus einer App", "Aus einer Datei"]} items={FROM} onPick={setFrom} /> } : now === "file" ? chooseFile() : now === "map" ? map() : now === "account" ? account() : place(now);
    return () => drawn;
  });
  return <SheetFrame steady title={parts().title!} hint={parts().hint} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
