import { For, Show, createSignal, onMount, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { Card, EmptyState, InfoTile, LanguagePicker, SettingsNav, type ComponentRow, type UpdateState } from "@glimstone/solid";
import { COFFEE_BUTTON_SVG, LANGUAGES, MAIL_SVG } from "@glimstone/core";
import { Backups } from "./backups.tsx";
import { AccountTile } from "./bank-tile.tsx";
import { Categories } from "./categories.tsx";
import { BankRow } from "./connect.tsx";
import { saveFile } from "./files.ts";
import { money } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { COMPONENTS, language, named, speak, t } from "./i18n.ts";
import { KiRow } from "./ki-connect.tsx";
import { serviceOf } from "./ki-services.ts";
import { Lock } from "./lock.tsx";
import { Looks } from "./looks.tsx";
import { People } from "./people.tsx";
import { others } from "./persons.ts";
import { hearNews } from "./push.ts";
import { Rules } from "./rules.tsx";
import { signOut, state } from "./state.ts";
import { active, attempt, isMine, open, prefer, setKi, tell } from "./store.ts";
import { Action, Row, SheetFrame, Switch, Tile, go, useWidth } from "./ui.tsx";
import { hears } from "./voice.tsx";
import { WidgetPage } from "./widget.tsx";
import { ask } from "./wire.ts";

const PAGES: [id: string, name: string, glyph: string, page: () => JSX.Element][] = [
  ["allgemein", t("General"), "IconGear", General],
  ["aussehen", t("Appearance|the page"), "IconTabLook", Looks],
  ["banken", t("Banks & crypto"), "IconBank", Banks],
  ["kategorien", t("Categories"), "IconPie", Categories],
  ["regeln", t("Rules"), "IconSort", Rules],
  ["ki", t("AI"), "IconKi", KiPage],
  ["personen", t("People"), "IconAccounts", People],
  ["widget", t("Widget"), "IconPhone", WidgetPage],
  ["sperre", t("Lock"), "IconTabSecurity", Lock],
  ["daten", t("Data"), "IconDatabase", Data],
  ["info", t("About"), "IconInfo", About],
];
const pageAt = (id?: string | null) => PAGES.find((p) => p[0] === id);
export const settingName = (id?: string) => pageAt(id)?.[1];
export const settingGlyph = (id: string) => pageAt(id)?.[2];
const GROUPS = [{ title: t("Settings"), items: PAGES.map(([id, label, glyph]) => ({ id, label, glyph: () => <Glyph name={glyph} size={18} />, href: `#/einstellungen/${id}` })) }];

export function Settings(props: { page?: string }) {
  const width = useWidth();
  const at = () => props.page ?? (width() === "phone" ? null : PAGES[0][0]);
  // An order from before a page was added or taken away does not fit any more.
  const kept = () => state.settings.length === PAGES.length && PAGES.every(([id]) => state.settings.includes(id));
  return (
    <>
      <SettingsNav
        class="settings" label={t("Settings")} groups={GROUPS} value={at()} backHref="#/einstellungen"
        order={kept() ? state.settings : null} onReorder={(settings) => prefer({ settings })} text={COMPONENTS.settingsNav}
      >
        <Dynamic component={pageAt(at())?.[3]} />
      </SettingsNav>
      <Show when={!at() && state.locked}><Action class="leave" label={t("Sign out")} glyph="IconSignOut" wide onClick={() => void signOut()} /></Show>
    </>
  );
}

function Banks() {
  const own = () => active().filter((a) => isMine(a) && !a.bank);
  return (
    <div class="stack gap">
      <Card title={t("Connected")} hueIndex={0}>
        <Show when={state.banks.length} fallback={<EmptyState nested art="empty-connections" title={t("Nothing connected yet.")} />}>
          <div class="glim-connection-list"><For each={state.banks}>{(b) => <BankRow bank={b} />}</For></div>
        </Show>
      </Card>
      <Show when={own().length}>
        <Card title={t("By hand")} hueIndex={1}><div class="rows"><For each={own()}>{(a) => <Row name={named(a.name)} tile={<AccountTile a={a} />} value={money(a.balance)} onClick={() => go(`konto/${a.id}`)} />}</For></div></Card>
      </Show>
      <Action label={t("Add an account")} glyph="IconAdd" main wide onClick={() => open({ kind: "connect" })} />
    </div>
  );
}

const WHAT_IT_IS = t("An AI explains your figures, categorises transactions and answers questions. Everything else works the same without it.");
/** Whoever was invited decides only whether the assistant hears of their accounts. */
function InvitedKi() {
  const service = () => serviceOf(state.ki.service);
  const goes = () => (service()?.own ? t("Your transactions go to the AI server you all use here.") : t("Your transactions go to {reader} for this.", { reader: service()?.reader ?? "" }));
  return (
    <Card title={t("Assistant")} hint={state.ki.offered ? `${goes()} ${t("While the switch is off, it learns nothing about your accounts, not even through the people you share them with.")}` : undefined} hueIndex={4}>
      <div class="stack">
        <p class="said">{WHAT_IT_IS}</p>
        <Show when={state.ki.offered} fallback={<p class="said">{t("No AI is switched on here right now. It's best to ask whoever set up CashCalibur.")}</p>}>
          <div class="rows"><Switch label={t("Use AI")} art="c-ki" checked={state.ki.on} onChange={(on) => void tell({ do: "assist", on })} /></div>
        </Show>
      </div>
    </Card>
  );
}
function OwnKi() {
  return (
    <div class="stack gap">
      <Show when={state.ki.service} fallback={<Card title={t("Assistant")} hueIndex={4}><p class="said">{WHAT_IT_IS}</p></Card>}>
        <Card title={t("Connected")} hint={others().length ? t("It only learns about the accounts of the others once they switch it on for themselves.") : undefined} hueIndex={0}>
          <div class="glim-connection-list"><KiRow /></div>
          <div class="rows"><Switch label={t("Use AI")} art="c-ki" checked={state.ki.on} onChange={(on) => setKi({ on })} /></div>
        </Card>
      </Show>
      <Show when={state.ki.on}>
        <Card title={t("What it does")} hint={`${t("It can't transfer any money. It writes notes right away and only suggests everything else.")}${hears ? ` ${t("When you speak, your browser often sends the recording to its maker, who turns it into text.")}` : ""}`} hueIndex={1}>
          <div class="rows">
            <Switch label={t("Explain the month")} art="z-kalender" checked={state.ki.review} onChange={(review) => setKi({ review })} />
            <Switch label={t("Answer questions")} art="z-fragezeichen" checked={state.ki.ask} onChange={(ask) => setKi({ ask })} />
            <Switch label={t("Categorise transactions")} art="b-ordner" checked={state.ki.sort} onChange={(sort) => setKi({ sort })} />
            <Switch label={t("Write notes")} art="j-hefte" checked={state.ki.notes} onChange={(notes) => setKi({ notes })} />
            <Switch label={t("Read receipts")} art="beleg" checked={state.ki.receipts} onChange={(receipts) => setKi({ receipts })} />
            <Switch label={t("Point out anything unusual")} art="z-megafon" checked={state.ki.finds} onChange={(finds) => setKi({ finds })} />
            <Switch label={t("Suggest ways to save")} art="z-sparferkel" checked={state.ki.saving} onChange={(saving) => setKi({ saving })} />
            <Switch label={t("Dictate transactions")} art="b-mikrofon" checked={state.ki.entry} onChange={(entry) => setKi({ entry })} />
          </div>
        </Card>
      </Show>
      <Action label={state.ki.service ? t("Connect another AI") : t("Connect an AI")} glyph="IconAdd" main={!state.ki.service} wide onClick={() => open({ kind: "ki-connect" })} />
    </div>
  );
}

function KiPage() {
  return <Show when={state.person.owner} fallback={<InvitedKi />}><OwnKi /></Show>;
}

const SPOKEN = LANGUAGES.filter((l) => ["en", "de"].includes(l.value));
function General() {
  const put = (key: string) => (on: boolean) => {
    if (on) void hearNews();
    void prefer({ notify: { ...state.notify, [key]: on } });
  };
  return (
    <div class="stack gap">
      <Card title={t("Language")} hueIndex={0}>
        <LanguagePicker value={language} languages={SPOKEN} onChange={speak} label={t("Language")} hideLabel width="fill" />
      </Card>
      <Card title={t("Notifications")} hueIndex={2}>
        <div class="rows">
          <Switch label={t("When money gets tight")} art="geldbeutel" checked={state.notify.low} onChange={put("low")} />
          <Switch label={t("When a limit is reached")} art="rechner" checked={state.notify.limit} onChange={put("limit")} />
          <Switch label={t("When a contract gets more expensive")} art="z-diagramm" checked={state.notify.price} onChange={put("price")} />
          <Switch label={t("Before bank access expires")} art="z-bank" checked={state.notify.access} onChange={put("access")} />
          <Show when={state.pot}><Switch label={t("When someone pays for everyone")} art="z-hand" checked={!!state.notify.pot} onChange={put("pot")} /></Show>
          <Show when={state.ki.on}><Switch label={t("Monthly review by the AI")} art="c-ki" checked={state.notify.review} onChange={put("review")} /></Show>
        </div>
      </Card>
      <Backups hueIndex={5} />
    </div>
  );
}

function Data() {
  return (
    <div class="stack gap">
      <Card title={t("Moving in")} hueIndex={1}>
        <div class="rows"><Row class="at-import" name={t("From another app")} sub={t("Finanzguru, Wallet, YNAB and others")} tile={<Tile art="g-umzug" />} onClick={() => open({ kind: "import" })} /></div>
      </Card>
      <Card title={t("Transactions")} hueIndex={6}>
        <div class="rows">
          <Row name={t("Import a bank statement")} tile={<Tile art="dokumente" />} plain onClick={() => open({ kind: "connect", way: "file" })} />
          <Row name={t("For your tax return")} sub={t("List, totals and receipts")} tile={<Tile art="b-paragraf" />} onClick={() => open({ kind: "tax" })} />
        </div>
      </Card>
    </div>
  );
}

const REPO = "https://github.com/junkerderprovinz/cashcalibur";
const Art = (props: { svg: string }) => <span style={{ display: "contents" }} innerHTML={props.svg} />;
const visit = (url: string) => () => { window.open(url, "_blank", "noopener"); };
/** What the server says about itself. `newest` is missing until it has looked for a release. */
interface Build { version: string; sqlite: string; newest?: string; checkedAt?: string }
function About() {
  const [build, setBuild] = createSignal<Build>();
  const [looking, setLooking] = createSignal<"checking" | "failed">();
  onMount(async () => setBuild(await ask<Build>("GET", "version").catch(() => undefined)));
  const look = async () => {
    setLooking("checking");
    try { setBuild(await ask<Build>("POST", "version")); setLooking(); } catch { setLooking("failed"); }
  };
  const version = () => build()?.version ?? "dev";
  const update = (): UpdateState => {
    const [doing, known] = [looking(), build()];
    if (doing) return { kind: doing };
    if (!known?.newest || !known.checkedAt) return { kind: "unchecked" };
    return known.newest === known.version ? { kind: "current", checkedAt: new Date(known.checkedAt) } : { kind: "available", version: known.newest };
  };
  const rows = (): ComponentRow[] => [
    { kind: "part", name: t("Server"), version: version(), hint: t("Fetches your transactions and adds everything up."), repoUrl: REPO },
    ...(build() ? [{ kind: "tool" as const, name: "SQLite", version: build()!.sqlite, hint: t("The database that holds your transactions."), repoUrl: "https://github.com/sqlite/sqlite" }] : []),
  ];
  const report = async () => {
    const text = await attempt(ask<string>("GET", "report"));
    if (text) saveFile(`${t("CashCalibur error report")}.txt`, "text/plain", text);
  };
  return (
    <div class="stack gap about">
      <InfoTile
        hueIndex={0}
        version={{ text: COMPONENTS.versionCard, name: "CashCalibur", version: version(), repoUrl: REPO, route: "guide", guideUrl: `${REPO}#update`, state: update(), onCheck: look, onWhatsNew: () => open({ kind: "news" }), autoRefused: t("CashCalibur can't replace itself inside a container.") }}
        components={{ text: COMPONENTS.componentsCard, name: "CashCalibur", rows: rows() }}
        help={{
          text: { title: t("Help"), hint: t("The error report contains the log and your settings, but no amounts, names or credentials."), report: t("Is something stuck, is something missing or do you have an idea? Feel free to open an issue on GitHub or send an email."), repoButton: "GitHub", mailButton: t("Email"), mailSubject: "CashCalibur", bugReport: t("Error report"), bugReportSub: t("Download") },
          repoUrl: REPO, repoGlyph: <Glyph name="IconGithub" size={24} />, mailAddress: "hello@halleluja.design", mailGlyph: <Art svg={MAIL_SVG} />, onBugReport: report, bugGlyph: <Glyph name="IconDiagnostics" size={24} />,
        }}
        about={{
          text: {
            title: t("About CashCalibur"),
            body: t("I forge CashCalibur all on my own, in my spare time, at a desk that has seen better castles. I'm a simple knight without a full treasury, and my apps don't earn me a single coin. Every line of code, every translation and every bug I fix comes out of my free hours."),
            coffee: t("If CashCalibur serves you well, toss a coin to your knight. It really helps, keeps the fire in the forge burning and pays for the coffee or the cola. Depends on my mood."),
            coffeeButton: t("Buy me a coffee"), paypalButton: "PayPal", cryptoButton: t("Crypto"),
          },
          onCoffee: visit("https://buymeacoffee.com/junkerderprovinz"), coffeeArt: <Art svg={COFFEE_BUTTON_SVG} />,
          onPaypal: visit("https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS"), paypalGlyph: <Glyph name="IconPayPal" size={24} />,
          onCrypto: visit("https://junkerderprovinz.github.io/junkerderprovinz/"), cryptoGlyph: <Glyph name="IconBitcoin" size={24} />,
        }}
      />
    </div>
  );
}

const NEWS = [t("Accounts at banks, exchanges and wallets, and cash by hand"), t("What's still free until payday, right on the overview"), t("Contracts in any rhythm, with a look at the next three months"), t("Split transactions and match refunds with what you bought"), t("Savings goals, loans with one-off repayments and collections for everything that belongs together")];
export const News = () => (
  <SheetFrame title={t("What's new")}>
    <Card title="1.0.0" hueIndex={0}><ul class="news"><For each={NEWS}>{(n) => <li>{n}</li>}</For></ul></Card>
  </SheetFrame>
);
