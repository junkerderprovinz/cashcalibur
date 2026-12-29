import { Show, createMemo, createSignal, onMount, untrack } from "solid-js";
import { confirmed } from "./access.ts";
import { ACCOUNT_PICTURES, AccountTile, accountArt, isPictured } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { ArtGrid, count } from "./categories.tsx";
import { SortPick } from "./connect-hand.tsx";
import { moved, type Account, type Art } from "./data.ts";
import { Field, SymbolButton, euroInput } from "./fields.tsx";
import { balanceToday } from "./forecast.ts";
import { currencyName, currencySign, money, plainAmount, toNumber } from "./format.ts";
import { onlyHere, whatGoes, whatStays } from "./leaving.ts";
import { SEEING, Seers, ShareRow, turnFor } from "./people.tsx";
import { given, sharedWith } from "./persons.ts";
import { sortOf } from "./sorts.ts";
import { actAll, set, state } from "./state.ts";
import { accountsAt, attempt, close, closeWithout, isMine, isSayable, say, synced, tell, worthOf } from "./store.ts";
import { Action, Drop, Row, SheetFrame, Switch, Tile, nav, saveFoot, steps } from "./ui.tsx";
import { forwardFoot } from "./way.tsx";
import { OwnPick } from "./which-account.tsx";
import { candidates, joining } from "./whose.ts";

/** A bank without an account in use has nothing left to fetch, so its connection goes with the last one. */
const cutBy = (a: Account) => (!a.archived && synced(a) && accountsAt(a.bank!).length === 1 ? a.bank : null);
/** Leaves the page of an account that is not there any more. */
function moveOn(a: Account, to: string) {
  if (location.hash !== `#/konto/${a.id}`) return;
  nav.replaced = true;
  location.replace(`#/${to}`);
}
/** Takes an account out of use, together with what points at it. Resolves to whether it went through. */
async function leave(a: Account, command: { do: string } & Record<string, unknown>) {
  const cut = cutBy(a);
  const { widget } = state;
  const done = await attempt(actAll([
    ...(cut ? [{ do: "dropBank", name: cut }] : []),
    command,
    ...(widget.shows === a.id ? [{ do: "prefs", patch: { widget: { ...widget, shows: "free" } } }] : []),
  ]).then(() => true));
  if (!done) return false;
  set({ off: state.off.filter((x) => x !== a.id) });
  close();
  moveOn(a, "vermoegen");
  return true;
}
async function archive(a: Account) {
  const cut = cutBy(a);
  if (await leave(a, { do: "patchAccount", id: a.id, archived: true })) say(`${a.name} liegt im Archiv${cut ? `, ${cut} ist getrennt` : ""}.`);
}
async function drop(a: Account, contracts: boolean) {
  const cut = cutBy(a);
  const gone = state.bookings.filter((b) => b.account === a.id).length;
  const along = contracts ? onlyHere(a).free : 0;
  if (await leave(a, { do: "deleteAccount", id: a.id, contracts })) say(`${a.name} ist gelöscht${gone ? `, mit ${count(gone)}` : ""}${along ? ` und ${along === 1 ? "einem Vertrag" : `${along} Verträgen`}` : ""}${cut ? `. ${cut} ist getrennt` : ""}.`);
}
async function join(a: Account, own: Account) {
  if (!(await attempt(confirmed(() => actAll(joining(a, own)).then(() => true))))) return;
  close();
  moveOn(a, `konto/${own.id}`);
  say(`${a.name} läuft jetzt unter ${own.name} weiter.`);
}
export async function bringBack(a: Account) {
  if (await tell({ do: "patchAccount", id: a.id, archived: false })) say(`${a.name} ist wieder da.`);
}

export function AccountWindow(props: { id: string }) {
  const account = () => state.accounts.find((a) => a.id === props.id && isMine(a));
  closeWithout(account);
  return <Show when={account()}>{(a) => <AccountForm a={a()} />}</Show>;
}
function AccountForm(props: { a: Account }) {
  const hand = () => props.a.bank === null;
  const mine = createMemo(() => state.bookings.filter((b) => b.account === props.a.id));
  const sayable = () => isSayable(props.a);
  /** Only an account that somebody keeps themselves has a balance to begin with. */
  const begins = () => !synced(props.a) && sayable();
  const own = () => (synced(props.a) && !props.a.archived ? candidates(props.a) : []);
  const first = () => Math.round((props.a.balance - moved(mine())) * 100) / 100;
  const [name, setName] = createSignal(untrack(() => props.a.name));
  const [art, setArt] = createSignal<Art | undefined>(untrack(() => props.a.art));
  const [start, setStart] = createSignal(untrack(() => plainAmount(first())));
  const [step, setStep] = createSignal<"form" | "art" | "drop" | "join" | "share">("form");
  const [sort, setSort] = createSignal(untrack(() => sortOf(props.a)));
  const [same, setSame] = createSignal<string>();
  const [along, setAlong] = createSignal(false);
  const { busy, run } = useBusy();
  const cut = () => cutBy(props.a);
  const shown = (): Account => ({ ...props.a, name: name().trim(), art: art(), sort: sort() });
  const amount = () => toNumber(start());
  const save = () => run(async () => {
    const opening = begins() && amount() !== first() ? { opening: amount() } : {};
    // The server goes by the name where nobody has said what an account is, so a new name could change what is chosen here.
    const said = sayable() && (sort() !== sortOf(props.a) || name().trim() !== props.a.name) ? { sort: sort() } : {};
    if (!(await tell({ do: "patchAccount", id: props.a.id, name: name().trim(), ...said, ...(hand() && art() && { art: art() }), ...opening }))) return;
    close();
    say(`${name().trim()} ist gespeichert.`);
  });
  const toForm = () => setStep("form");
  const parts = steps(step, (at) => {
    if (at === "art") return { title: "Bild wählen", back: toForm, body: <ArtGrid from={ACCOUNT_PICTURES} hint="Zum Beispiel Sparschwein" value={accountArt(shown())} onPick={(x) => { setArt(x); toForm(); }} /> };
    if (at === "share") return {
      title: "Freigeben", back: toForm, hint: SEEING,
      body: <div class="stack"><Seers value={given(props.a)} of={[props.a]} onTurn={(person) => void turnFor([props.a.id], person)} /></div>,
      foot: <Action label="Zurück" glyph="IconBack" onClick={toForm} />,
    };
    if (at === "join") {
      const picked = () => own().find((x) => x.id === same());
      return {
        title: "Welches Konto ist das?", back: toForm,
        body: <OwnPick a={props.a} own={own()} picked={picked()} onPick={setSame} />,
        foot: forwardFoot(toForm, "Zusammenlegen", "IconCheck", () => void run(() => join(props.a, picked()!)), () => busy() || !picked()),
      };
    }
    if (at === "drop")
      return {
        title: `${props.a.name} löschen?`, back: toForm,
        body: (
          <div class="stack">
            <p class="said">{whatGoes(props.a, cut(), along())}</p>
            <Show when={onlyHere(props.a).free}><div class="rows"><Switch label="Diese Verträge auch löschen" art="y-vertrag" checked={along()} onChange={setAlong} /></div></Show>
            <Show when={!props.a.archived && whatStays(props.a)}>{(kept) => <div class="rows"><Row name="Lieber archivieren" sub={kept()} tile={<Tile art="z-kiste" />} onClick={() => { if (!busy()) void run(() => archive(props.a)); }} /></div>}</Show>
          </div>
        ),
        foot: <><Action label="Abbrechen" glyph="IconClose" onClick={close} /><Action label="Löschen" ask="Wirklich löschen?" glyph="IconTrash" disabled={busy()} onClick={() => void run(() => drop(props.a, along()))} /></>,
      };
    return {
      title: "Konto bearbeiten",
      hint: props.a.archived ? undefined : `Archivieren blendet das Konto aus${worthOf(props.a) !== 0 ? ", es zählt dann nicht mehr zum Vermögen" : ""}. ${cut() ? `${cut()} wird dabei getrennt, die` : "Die"} Buchungen bleiben.`,
      body: (
        <div class="stack">
          <Show when={hand()} fallback={<span class="account-label"><AccountTile a={props.a} />{props.a.bank}</span>}><SymbolButton art={accountArt(shown())} tile={isPictured(shown()) ? undefined : <AccountTile a={shown()} />} onClick={() => setStep("art")} /></Show>
          <Field label="Name" value={name()} onChange={setName} />
          <Show when={sayable()}><SortPick value={sort()} onChange={setSort} /></Show>
          <Show when={begins()}><Field label="Anfangsstand" hint={`Anfangsstand in ${currencySign()}`} value={start()} onChange={setStart} clean={euroInput} number /></Show>
          <ShareRow value={given(props.a)} sub={sharedWith(props.a)} onClick={() => setStep("share")} />
          <Show when={own().length}><div class="rows"><Row name="Mit einem eigenen Konto zusammenlegen" tile={<Tile glyph="IconLink" />} onClick={() => setStep("join")} /></div></Show>
          <Show when={props.a.archived} fallback={<Action label="Archivieren" glyph="IconArchive" wide disabled={busy()} onClick={() => void run(() => archive(props.a))} />}>
            <Action label="Zurückholen" glyph="IconRestore" wide disabled={busy()} onClick={() => void run(async () => { await bringBack(props.a); close(); })} />
          </Show>
        </div>
      ),
      foot: <><Drop onClick={() => setStep("drop")} />{saveFoot("Speichern", () => void save(), () => busy() || !name().trim() || (begins() && Number.isNaN(amount())))}</>,
    };
  });
  return <SheetFrame steady title={parts().title!} hint={parts().hint} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}

/** Sets the balance to what is really there. The difference becomes a booking, so the days before stay right. */
export function BalanceWindow(props: { id: string }) {
  let input!: HTMLInputElement;
  const account = () => state.accounts.find((a) => a.id === props.id);
  closeWithout(account);
  const balance = () => { const a = account(); return a ? balanceToday(a) : 0; };
  const [value, setValue] = createSignal("");
  const { busy, run } = useBusy();
  const now = () => toNumber(value());
  const more = () => Math.round((now() - balance()) * 100) / 100;
  const ready = () => !!value() && !Number.isNaN(now()) && more() !== 0;
  const hint = () => (state.hide ? "0,00" : plainAmount(balance()));
  const type = () => { input.value = euroInput(input.value); setValue(input.value); };
  onMount(() => input.focus({ preventScroll: true }));
  const save = () => run(async () => {
    const text = `${account()!.name} steht jetzt bei ${money(now())}.`;
    if (!(await tell({ do: "balance", account: props.id, balance: now() }))) return;
    close();
    say(text);
  });
  return (
    <SheetFrame title="Stand korrigieren" hint="Der Unterschied steht als Korrektur in den Buchungen und zählt nicht als Ausgabe." foot={saveFoot("Übernehmen", () => void save(), () => busy() || !account() || !ready(), "IconCheck")}>
      <div class="stack">
        <label class="amount"><input ref={input} autocomplete="off" inputMode="decimal" aria-label={`Was wirklich drauf ist, in ${currencyName()}`} placeholder={hint()} style={{ width: `${Math.max(hint().length, value().length) + 0.3}ch` }} value={value()} onInput={type} /><span aria-hidden="true">{currencySign()}</span></label>
        <p class="quiet center">{ready() ? `${money(Math.abs(more()))} ${more() < 0 ? "weniger" : "mehr"} als bisher` : `Bisher ${money(balance())}`}</p>
      </div>
    </SheetFrame>
  );
}
