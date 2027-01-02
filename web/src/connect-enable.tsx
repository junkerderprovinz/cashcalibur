import { Select } from "@glimstone/solid/Select";
import { For, Show, createEffect, createMemo, createSignal, on, onMount, type Accessor, type JSX } from "solid-js";
import { BANK_LIMITS, countriesIn, countryName, fileOnly, findBanks, type Listed } from "./bank-list.ts";
import { BankTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { apart, leaving } from "./came-back.ts";
import { Field } from "./fields.tsx";
import { toClipboard } from "./files.ts";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";
import { applicationIn } from "./key-file.ts";
import { pickFile } from "./pick-file.ts";
import { sentence } from "./refusals.ts";
import { state } from "./state.ts";
import { attempt } from "./store.ts";
import { SearchField } from "./tiles.tsx";
import { Action, Row, Typing, type FrameParts } from "./ui.tsx";
import { HandHint, forwardFoot, lookedFor, ownersPart, walk, type Way } from "./way.tsx";
import { ask, type Refused } from "./wire.ts";

const RETURN = `${location.origin}/api/enable/return`;
const HOME = new Intl.Locale(navigator.language).region ?? "DE";
/** How many rows are drawn at a time. Europe has thousands of banks. */
const DRAWN = 60;

let opened: Window | null = null;
/** A small window over the middle of this one, which a phone shows as a tab. It has to open right in the click, or the browser holds it back. */
function bankWindow() {
  opened?.close();
  const width = 560, height = Math.min(820, screen.availHeight);
  opened = window.open("", "", `popup,width=${width},height=${height},left=${Math.round(screenX + (outerWidth - width) / 2)},top=${Math.round(screenY + (outerHeight - height) / 2)}`);
  if (opened) {
    // The bank gets no hold on this page.
    opened.opener = null;
    opened.document.title = t("To the bank");
    opened.document.documentElement.style.background = getComputedStyle(document.body).backgroundColor;
  }
  return opened;
}
/** Hands over to the bank, which sends the browser back once the user has decided. */
async function leaveFor(what: { bank: string; country: string; business: boolean } | { renew: string }) {
  const own = bankWindow();
  const way = await attempt(ask<{ url: string }>("POST", "enable/start", { ...what, address: location.origin }));
  if (!way) {
    own?.close();
    return false;
  }
  leaving(!!own);
  (own ?? window).location.href = way.url;
  return true;
}
function toBank(name: string, back: () => void, what: Parameters<typeof leaveFor>[0]): Accessor<FrameParts> {
  const { busy, run } = useBusy();
  const [gone, setGone] = createSignal(false);
  const there = () => gone() && apart();
  const go = () => run(async () => setGone(await leaveFor(what)));
  return () => ({
    title: name, back,
    body: (
      <Show when={there()} fallback={<div class="stack"><p class="said">{t("Next you sign in at your bank and allow reading. The app can't transfer any money.")}</p><Show when={BANK_LIMITS[name]?.text}>{(text) => <p class="note">{text()}</p>}</Show><Show when={"bank" in what}><HandHint /></Show></div>}>
        <div class="stack"><p class="said" role="status">{t("Your bank is open in a window of its own. Once you're done there, it closes and your accounts show up here.")}</p></div>
      </Show>
    ),
    foot: <Show when={there()} fallback={forwardFoot(back, t("To the bank"), "IconExternalLink", () => void go(), busy)}>{forwardFoot(back, t("Open it again"), "IconExternalLink", () => void go(), busy)}</Show>,
  });
}
/** Allows the access to a bank again that is here already. */
export function renewEnable(way: Way, bank: string): Accessor<FrameParts> {
  return toBank(bank, way.back, { renew: bank });
}

const APPLICATIONS = "https://enablebanking.com/cp/applications";
const ToEnable = () => <Action label={t("Open Enable Banking")} glyph="IconExternalLink" wide onClick={() => { window.open(APPLICATIONS, "_blank", "noopener"); }} />;
const Copied = (props: { name: string; text: string }) => (
  <Row name={props.name} sub={props.text} class="copied" end={<Glyph name="IconCopy" size={18} />} onClick={() => void toClipboard(props.text, t("{what} is copied.", { what: props.name }))} />
);
const ReturnAddress = () => <div class="rows"><Copied name={t("Redirect URL")} text={RETURN} /></div>;
const Step = (props: { n: number; title: string; text: string; children: JSX.Element }) => (
  <li class="guide-step"><span class="guide-n glim-num" aria-hidden="true">{props.n}</span><div class="stack"><h3>{props.title}</h3><p class="from">{props.text}</p>{props.children}</div></li>
);

/** Works for every bank that Enable Banking reaches, once the user has their own access there. */
export function byEnable(way: Way, byStatement: (bank: string) => void) {
  const [at, setAt] = createSignal<"wait" | "setup" | "left" | "banks" | Listed>("wait");
  const [banks, setBanks] = createSignal<Listed[]>();
  const [trouble, setTrouble] = createSignal<string>();
  const [missing, setMissing] = createSignal({ address: false, accounts: false });
  const toBanks = () => setAt("banks");
  const load = async () => {
    setTrouble();
    toBanks();
    await ask<Listed[]>("GET", "enable/banks").then(setBanks, (e: Refused) => (e.code === "enable_missing" ? setAt("setup") : setTrouble(e.code)));
  };
  const arrive = async () => {
    try {
      if ((await ask<{ ready: boolean }>("GET", "enable")).ready) await load();
      else setAt("setup");
    } catch (e) {
      setTrouble((e as Refused).code);
      toBanks();
    }
  };
  void arrive();

  const setUp = (): FrameParts => {
    const [app, setApp] = createSignal("");
    const [key, setKey] = createSignal<File>();
    const { busy, run } = useBusy();
    const choose = async () => { const file = await pickFile(".pem,.key"); if (file) { setKey(file); setApp(applicationIn(file.name) ?? ""); } };
    const go = () => run(async () => {
      const done = await attempt(ask<{ active: boolean; allowed: boolean }>("PUT", "enable", { app: app().trim(), key: await key()!.text(), address: location.origin }));
      if (!done) return;
      setMissing({ address: !done.allowed, accounts: !done.active });
      if (done.allowed && done.active) void load();
      else setAt("left");
    });
    return {
      title: t("Set up Enable Banking"), back: way.back,
      body: (
        <div class="stack">
          <p class="said">{t("You only do this once, and then it covers banks all over Europe.")}</p>
          <ol class="guide">
            <Step n={1} title={t("Sign in there")} text={t("Your email address is enough. Enable Banking sends you a link, so there's no password to think up.")}><ToEnable /></Step>
            <Step n={2} title={t("Register an application")} text={t("Pick Production and let the browser generate the key. The form also asks for the details below. Tap one to copy it, then paste it there.")}>
              <div class="rows">
                <Copied name={t("Name|of the application")} text="CashCalibur" />
                <Copied name={t("Redirect URL")} text={RETURN} />
                <Copied name={t("Privacy and terms")} text={`${location.origin}/`} />
              </div>
            </Step>
            <Step n={3} title={t("Hand over the key file")} text={t("Your browser saved it when you registered. It's in your downloads and ends in .pem.")}>
              <Show when={key()} fallback={<Action label={t("Choose the key file")} glyph="IconUpload" wide onClick={() => void choose()} />}>{(file) => <div class="rows"><Row name={t("Key file")} sub={file().name} class="copied" end={<Glyph name="IconCheck" size={18} />} onClick={() => void choose()} /></div>}</Show>
              <Show when={key() && !applicationIn(key()!.name)}><p class="from" ref={(el) => onMount(() => el.scrollIntoView({ block: "center" }))}>{t("The name of this file doesn't say which application it belongs to. You find the ID next to the application.")}</p><Field label={t("Application ID")} glyph="IconKey" value={app()} onChange={setApp} /></Show>
            </Step>
          </ol>
        </div>
      ),
      foot: forwardFoot(way.back, t("Continue"), "IconForward", () => void go(), () => busy() || !app().trim() || !key()),
    };
  };
  const whatIsLeft = (): FrameParts => ({
    title: t("Almost done"), back: () => setAt("setup"),
    body: (
      <div class="stack">
        <Show when={missing().accounts}><p class="said">{t("Enable Banking doesn't know your accounts yet. On their page, press “Activate by linking accounts” next to your application and sign in at your bank. Do that once for each bank.")}</p><ToEnable /></Show>
        <Show when={missing().address}><p class="note warn">{t("The redirect URL is still missing at Enable Banking. Without it you won't find your way back here from the bank.")}</p><ReturnAddress /></Show>
      </div>
    ),
    foot: forwardFoot(() => setAt("setup"), t("Continue"), "IconForward", () => void load()),
  });
  const list = (): FrameParts => {
    const [find, setFind] = createSignal(lookedFor(way));
    const [country, setCountry] = createSignal("");
    const [drawn, setDrawn] = createSignal(DRAWN);
    let box: HTMLDivElement | undefined;
    const hits = createMemo(() => findBanks(banks() ?? [], find(), HOME, country()));
    createEffect(on(hits, () => { setDrawn(DRAWN); if (box) box.scrollTop = 0; }, { defer: true }));
    const draw = (e: Event & { currentTarget: HTMLElement }) => { const { scrollTop, clientHeight, scrollHeight } = e.currentTarget; if (scrollHeight - scrollTop < 3 * clientHeight) setDrawn((n) => Math.min(n + DRAWN, hits().length)); };
    const countries = () => [{ value: "", label: t("All countries") }, ...countriesIn(banks()!).map((c) => ({ value: c.code, label: c.name }))];
    const nothing = () => !hits().length && !fileOnly(find()).length;
    const sub = (b: Listed) => (b.connected && b.connected !== way.bank ? t("already connected") : (BANK_LIMITS[b.name]?.short ?? (b.country === (country() || HOME) ? undefined : countryName(b.country))));
    return {
      title: t("Which bank?"), back: way.back,
      body: (
        <div class="stack">
          <SearchField label={t("Search for a bank")} hint={t("Name of your bank")} value={find()} onChange={setFind} />
          <Show when={!trouble()} fallback={<><p class="nothing">{sentence(trouble()!)}</p><Action label={t("Try again")} glyph="IconRetry" wide onClick={() => void load()} /><Show when={state.person.owner}><Action label={t("Enter the access details again")} glyph="IconKey" wide onClick={() => setAt("setup")} /></Show></>}>
            <Show when={banks()} fallback={<Typing />}>
              <Select label={t("Country")} hideLabel width="fill" options={countries()} value={country()} onChange={setCountry} />
              <div ref={box} class="rows banklist" onScroll={draw}>
                <For each={hits().slice(0, drawn())}>{(b) => <Row name={b.name} sub={sub(b)} tile={<BankTile bank={b.name} />} onClick={() => setAt(b)} />}</For>
                <For each={fileOnly(find())}>{(name) => <Row name={name} sub={BANK_LIMITS[name].short} tile={<BankTile bank={name} />} onClick={() => byStatement(name)} />}</For>
                <Show when={nothing()}><p class="nothing">{t("I can't find this bank. Try a part of its name.")}</p></Show>
              </div>
            </Show>
          </Show>
        </div>
      ),
    };
  };
  return walk(at, (now) => {
    if (typeof now === "object") return toBank(now.name, toBanks, { bank: now.name, country: now.country, business: !now.personal });
    const parts = now === "wait" ? { title: "Enable Banking", back: way.back, body: <Typing /> } : now === "setup" ? (state.person.owner ? setUp() : ownersPart("Enable Banking", way.back, t("Access to Enable Banking is still missing here. It's best to ask whoever set up CashCalibur. After that you can connect your bank."))) : now === "left" ? whatIsLeft() : list();
    return () => parts;
  });
}
