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
import { named, plural, t } from "./i18n.ts";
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
  if (await leave(a, { do: "patchAccount", id: a.id, archived: true })) say(cut ? t("{name} is in the archive, {bank} is disconnected.", { name: named(a.name), bank: named(cut) }) : t("{name} is in the archive.", { name: named(a.name) }));
}
async function drop(a: Account, contracts: boolean) {
  const cut = cutBy(a);
  const gone = state.bookings.filter((b) => b.account === a.id).length;
  const along = contracts ? onlyHere(a).free : 0;
  if (!(await leave(a, { do: "deleteAccount", id: a.id, contracts }))) return;
  const values = { name: named(a.name), bookings: count(gone) };
  const said = !gone ? t("{name} is deleted.", values) : !along ? t("{name} is deleted, with {bookings}.", values) : plural(along, "{name} is deleted, with {bookings} and one contract.", "{name} is deleted, with {bookings} and {n} contracts.", values);
  say(cut ? `${said} ${t("{bank} is disconnected.", { bank: named(cut) })}` : said);
}
async function join(a: Account, own: Account) {
  if (!(await attempt(confirmed(() => actAll(joining(a, own)).then(() => true))))) return;
  close();
  moveOn(a, `konto/${own.id}`);
  say(t("{name} now carries on as {own}.", { name: named(a.name), own: named(own.name) }));
}
export async function bringBack(a: Account) {
  if (await tell({ do: "patchAccount", id: a.id, archived: false })) say(t("{name} is back.", { name: named(a.name) }));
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
  const [name, setName] = createSignal(untrack(() => named(props.a.name)));
  const [art, setArt] = createSignal<Art | undefined>(untrack(() => props.a.art));
  const [start, setStart] = createSignal(untrack(() => plainAmount(first())));
  const [step, setStep] = createSignal<"form" | "art" | "drop" | "join" | "share">("form");
  const [sort, setSort] = createSignal(untrack(() => sortOf(props.a)));
  const [same, setSame] = createSignal<string>();
  const [along, setAlong] = createSignal(false);
  const { busy, run } = useBusy();
  const cut = () => cutBy(props.a);
  /** What to store, which for a name that came with the app is not what the field shows. */
  const called = () => (name().trim() === named(props.a.name) ? props.a.name : name().trim());
  const shown = (): Account => ({ ...props.a, name: called(), art: art(), sort: sort() });
  const amount = () => toNumber(start());
  const save = () => run(async () => {
    const opening = begins() && amount() !== first() ? { opening: amount() } : {};
    // The server goes by the name where nobody has said what an account is, so a new name could change what is chosen here.
    const said = sayable() && (sort() !== sortOf(props.a) || called() !== props.a.name) ? { sort: sort() } : {};
    if (!(await tell({ do: "patchAccount", id: props.a.id, name: called(), ...said, ...(hand() && art() && { art: art() }), ...opening }))) return;
    close();
    say(t("{name} is saved.", { name: name().trim() }));
  });
  const toForm = () => setStep("form");
  const parts = steps(step, (at) => {
    if (at === "art") return { title: t("Choose a picture"), back: toForm, body: <ArtGrid from={ACCOUNT_PICTURES} hint={t("For example piggy bank")} value={accountArt(shown())} onPick={(x) => { setArt(x); toForm(); }} /> };
    if (at === "share") return {
      title: t("Share|an account"), back: toForm, hint: SEEING,
      body: <div class="stack"><Seers value={given(props.a)} of={[props.a]} onTurn={(person) => void turnFor([props.a.id], person)} /></div>,
      foot: <Action label={t("Back")} glyph="IconBack" onClick={toForm} />,
    };
    if (at === "join") {
      const picked = () => own().find((x) => x.id === same());
      return {
        title: t("Which account is this?"), back: toForm,
        body: <OwnPick a={props.a} own={own()} picked={picked()} onPick={setSame} />,
        foot: forwardFoot(toForm, t("Merge"), "IconCheck", () => void run(() => join(props.a, picked()!)), () => busy() || !picked()),
      };
    }
    if (at === "drop")
      return {
        title: t("Delete {name}?", { name: named(props.a.name) }), back: toForm,
        body: (
          <div class="stack">
            <p class="said">{whatGoes(props.a, cut(), along())}</p>
            <Show when={onlyHere(props.a).free}><div class="rows"><Switch label={t("Delete these contracts too")} art="y-vertrag" checked={along()} onChange={setAlong} /></div></Show>
            <Show when={!props.a.archived && whatStays(props.a)}>{(kept) => <div class="rows"><Row name={t("Archive it instead")} sub={kept()} tile={<Tile art="z-kiste" />} onClick={() => { if (!busy()) void run(() => archive(props.a)); }} /></div>}</Show>
          </div>
        ),
        foot: <><Action label={t("Cancel")} glyph="IconClose" onClick={close} /><Action label={t("Delete")} ask={t("Really delete?")} glyph="IconTrash" disabled={busy()} onClick={() => void run(() => drop(props.a, along()))} /></>,
      };
    return {
      title: t("Edit account"),
      hint: props.a.archived ? undefined : [
        worthOf(props.a) !== 0 ? t("Archiving hides the account, and it no longer counts towards your net worth.") : t("Archiving hides the account."),
        cut() ? t("{bank} is disconnected, the transactions stay.", { bank: named(cut()!) }) : t("The transactions stay."),
      ].join(" "),
      body: (
        <div class="stack">
          <Show when={hand()} fallback={<span class="account-label"><AccountTile a={props.a} />{named(props.a.bank!)}</span>}><SymbolButton art={accountArt(shown())} tile={isPictured(shown()) ? undefined : <AccountTile a={shown()} />} onClick={() => setStep("art")} /></Show>
          <Field label={t("Name")} value={name()} onChange={setName} />
          <Show when={sayable()}><SortPick value={sort()} onChange={setSort} /></Show>
          <Show when={begins()}><Field label={t("Opening balance")} hint={t("Opening balance in {currency}", { currency: currencySign() })} value={start()} onChange={setStart} clean={euroInput} number /></Show>
          <ShareRow value={given(props.a)} sub={sharedWith(props.a)} onClick={() => setStep("share")} />
          <Show when={own().length}><div class="rows"><Row name={t("Merge with an account of your own")} tile={<Tile glyph="IconLink" />} onClick={() => setStep("join")} /></div></Show>
          <Show when={props.a.archived} fallback={<Action label={t("Archive|an account")} glyph="IconArchive" wide disabled={busy()} onClick={() => void run(() => archive(props.a))} />}>
            <Action label={t("Bring back")} glyph="IconRestore" wide disabled={busy()} onClick={() => void run(async () => { await bringBack(props.a); close(); })} />
          </Show>
        </div>
      ),
      foot: <><Drop onClick={() => setStep("drop")} />{saveFoot(t("Save"), () => void save(), () => busy() || !name().trim() || (begins() && Number.isNaN(amount())))}</>,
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
  const hint = () => (plainAmount(state.hide ? 0 : balance()));
  const type = () => { input.value = euroInput(input.value); setValue(input.value); };
  onMount(() => input.focus({ preventScroll: true }));
  const save = () => run(async () => {
    const text = t("{name} is now at {sum}.", { name: named(account()!.name), sum: money(now()) });
    if (!(await tell({ do: "balance", account: props.id, balance: now() }))) return;
    close();
    say(text);
  });
  return (
    <SheetFrame title={t("Correct the balance")} hint={t("The difference shows up as a correction among the transactions and doesn't count as spending.")} foot={saveFoot(t("Apply"), () => void save(), () => busy() || !account() || !ready(), "IconCheck")}>
      <div class="stack">
        <label class="amount"><input ref={input} autocomplete="off" inputMode="decimal" aria-label={t("What's really in it, in {currency}", { currency: currencyName() })} placeholder={hint()} style={{ width: `${Math.max(hint().length, value().length) + 0.3}ch` }} value={value()} onInput={type} /><span aria-hidden="true">{currencySign()}</span></label>
        <p class="quiet center">{!ready() ? t("So far {sum}", { sum: money(balance()) }) : more() < 0 ? t("{sum} less than before", { sum: money(-more()) }) : t("{sum} more than before", { sum: money(more()) })}</p>
      </div>
    </SheetFrame>
  );
}
