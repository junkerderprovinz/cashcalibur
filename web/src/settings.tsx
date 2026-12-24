import { For, Show, createSignal, onMount, type JSX } from "solid-js";
import { Dynamic } from "solid-js/web";
import { AppPasswordCard, Card, EmptyState, InfoTile, LanguagePicker, SettingsNav, type AppPasswordAnswer, type ComponentRow, type UpdateState } from "@glimstone/solid";
import { COFFEE_BUTTON_SVG, LANGUAGES, MAIL_SVG, componentText } from "@glimstone/core";
import { Backups } from "./backups.tsx";
import { AccountTile } from "./bank-tile.tsx";
import { Categories } from "./categories.tsx";
import { BankRow } from "./connect.tsx";
import { canAsk, remember } from "./curtain.ts";
import { saveFile } from "./files.ts";
import { money } from "./format.ts";
import { device } from "./gate.tsx";
import { Glyph } from "./glyph.tsx";
import { KiRow } from "./ki-connect.tsx";
import { Looks } from "./looks.tsx";
import { hearNews } from "./push.ts";
import { sentence } from "./refusals.ts";
import { Rules } from "./rules.tsx";
import { setOnDevice, state, sync } from "./state.ts";
import { active, attempt, open, prefer, say, setKi } from "./store.ts";
import { Together } from "./together.tsx";
import { Action, Row, SheetFrame, Switch, Tile, go, useWidth } from "./ui.tsx";
import { WidgetPage } from "./widget.tsx";
import { ask, type Refused } from "./wire.ts";

const PAGES: [id: string, name: string, glyph: string, page: () => JSX.Element][] = [
  ["allgemein", "Allgemein", "IconGear", General],
  ["aussehen", "Aussehen", "IconTabLook", Looks],
  ["banken", "Banken & Krypto", "IconBank", Banks],
  ["kategorien", "Kategorien", "IconPie", Categories],
  ["regeln", "Regeln", "IconSort", Rules],
  ["ki", "KI", "IconKi", KiPage],
  ["zuzweit", "Zu zweit", "IconAccounts", Together],
  ["widget", "Widget", "IconPhone", WidgetPage],
  ["sperre", "Sperre", "IconTabSecurity", Lock],
  ["daten", "Daten", "IconDatabase", Data],
  ["info", "Info", "IconInfo", About],
];
const pageAt = (id?: string | null) => PAGES.find((p) => p[0] === id);
export const settingName = (id?: string) => pageAt(id)?.[1];
const words = componentText("de");
const GROUPS = [{ title: "Einstellungen", items: PAGES.map(([id, label, glyph]) => ({ id, label, glyph: () => <Glyph name={glyph} size={18} />, href: `#/einstellungen/${id}` })) }];

export function Settings(props: { page?: string }) {
  const width = useWidth();
  const at = () => props.page ?? (width() === "phone" ? null : PAGES[0][0]);
  // An order from before a page was added or taken away does not fit any more.
  const kept = () => state.settings.length === PAGES.length && PAGES.every(([id]) => state.settings.includes(id));
  return (
    <SettingsNav
      class="settings" label="Einstellungen" groups={GROUPS} value={at()} backHref="#/einstellungen"
      order={kept() ? state.settings : null} onReorder={(settings) => prefer({ settings })} text={words.settingsNav}
    >
      <Dynamic component={pageAt(at())?.[3]} />
    </SettingsNav>
  );
}

function Banks() {
  const own = () => active().filter((a) => !a.bank);
  return (
    <div class="stack gap">
      <Card title="Verbunden" hueIndex={0}>
        <Show when={state.banks.length} fallback={<EmptyState nested art="empty-connections" title="Noch nichts verbunden." />}>
          <div class="glim-connection-list"><For each={state.banks}>{(b) => <BankRow bank={b} />}</For></div>
        </Show>
      </Card>
      <Show when={own().length}>
        <Card title="Von Hand" hueIndex={1}><div class="rows"><For each={own()}>{(a) => <Row name={a.name} tile={<AccountTile a={a} />} value={money(a.balance)} onClick={() => go(`konto/${a.id}`)} />}</For></div></Card>
      </Show>
      <Action label="Konto hinzufügen" glyph="IconAdd" main wide onClick={() => open({ kind: "connect" })} />
    </div>
  );
}

function KiPage() {
  return (
    <div class="stack gap">
      <Show when={state.ki.service} fallback={<Card title="Assistent" hueIndex={4}><p class="said">Eine KI erklärt dir deine Zahlen, ordnet Buchungen zu und beantwortet Fragen. Ohne sie geht alles andere genauso.</p></Card>}>
        <Card title="Verbunden" hueIndex={0}>
          <div class="glim-connection-list"><KiRow /></div>
          <div class="rows"><Switch label="KI verwenden" art="c-ki" checked={state.ki.on} onChange={(on) => setKi({ on })} /></div>
        </Card>
      </Show>
      <Show when={state.ki.on}>
        <Card title="Was sie macht" hint="Überweisen kann sie nichts. Notizen trägt sie gleich ein, alles andere schlägt sie dir nur vor." hueIndex={1}>
          <div class="rows">
            <Switch label="Den Monat erklären" art="z-kalender" checked={state.ki.review} onChange={(review) => setKi({ review })} />
            <Switch label="Fragen beantworten" art="z-fragezeichen" checked={state.ki.ask} onChange={(ask) => setKi({ ask })} />
            <Switch label="Buchungen zuordnen" art="b-ordner" checked={state.ki.sort} onChange={(sort) => setKi({ sort })} />
            <Switch label="Notizen eintragen" art="j-hefte" checked={state.ki.notes} onChange={(notes) => setKi({ notes })} />
            <Switch label="Kassenzettel lesen" art="beleg" checked={state.ki.receipts} onChange={(receipts) => setKi({ receipts })} />
            <Switch label="Auffälliges melden" art="z-megafon" checked={state.ki.finds} onChange={(finds) => setKi({ finds })} />
            <Switch label="Sparen vorschlagen" art="z-sparferkel" checked={state.ki.saving} onChange={(saving) => setKi({ saving })} />
            <Switch label="Buchungen diktieren" art="b-mikrofon" checked={state.ki.entry} onChange={(entry) => setKi({ entry })} />
          </div>
        </Card>
      </Show>
      <Action label={state.ki.service ? "Andere KI verbinden" : "KI verbinden"} glyph="IconAdd" main={!state.ki.service} wide onClick={() => open({ kind: "ki-connect" })} />
    </div>
  );
}

const SPOKEN = LANGUAGES.filter((l) => l.value === "de");
function General() {
  const put = (key: string) => (on: boolean) => {
    if (on) void hearNews();
    void prefer({ notify: { ...state.notify, [key]: on } });
  };
  return (
    <div class="stack gap">
      <Card title="Sprache" hueIndex={0}>
        <LanguagePicker value="de" languages={SPOKEN} onChange={() => undefined} label="Sprache" hideLabel width="fill" />
      </Card>
      <Card title="Mitteilungen" hueIndex={2}>
        <div class="rows">
          <Switch label="Wenn das Geld knapp wird" art="geldbeutel" checked={state.notify.low} onChange={put("low")} />
          <Switch label="Wenn ein Limit erreicht ist" art="rechner" checked={state.notify.limit} onChange={put("limit")} />
          <Switch label="Wenn ein Vertrag teurer wird" art="z-diagramm" checked={state.notify.price} onChange={put("price")} />
          <Switch label="Bevor ein Bankzugriff abläuft" art="z-bank" checked={state.notify.access} onChange={put("access")} />
          <Show when={state.ki.on}><Switch label="Monatsrückblick der KI" art="c-ki" checked={state.notify.review} onChange={put("review")} /></Show>
        </div>
      </Card>
      <Backups hueIndex={5} />
    </div>
  );
}

const passwordWords = { ...words.appPasswordCard, shortHint: "Es braucht mindestens 8 Zeichen. Ab {min} ist es deutlich schwerer zu erraten.", removeText: "Ohne Passwort lässt sich alles wieder lesen, was {app} speichert, auch jede neue Sicherung." };
function Lock() {
  const change = async (current: string, next: string): Promise<AppPasswordAnswer> => {
    try {
      await ask("PUT", "password", { current, next, device: device() });
    } catch (e) {
      const { code } = e as Refused;
      if (code === "wrong_password") return "wrongPassword";
      throw new Error(code === "password_needed" ? "Solange ihr zu zweit seid, braucht jeder ein Passwort." : sentence(code));
    }
    if (!next) setOnDevice({ lock: false });
    await sync();
  };
  const lock = async (on: boolean) => {
    if (!on) return setOnDevice({ lock: false });
    if (!state.locked) return say("Setz dafür zuerst ein Passwort.");
    if (!(await canAsk())) return say("Das klappt nur über https und auf einem Gerät, das dich erkennt.");
    if (await remember(state.person.name)) setOnDevice({ lock: true });
  };
  return (
    <div class="stack gap">
      <Card title="Sperre" hueIndex={4}>
        <div class="rows">
          <Switch label="Mit Fingerabdruck öffnen" art="c-passwort" checked={state.lock} onChange={lock} />
          <Switch label="Beträge verbergen" art="h-theatermaske" checked={state.hide} onChange={(hide) => setOnDevice({ hide })} />
        </div>
      </Card>
      <AppPasswordCard passwordSet={state.locked} onPassword={change} notify={say} text={passwordWords} app="CoinTriumph" hueIndex={5} />
    </div>
  );
}

function Data() {
  return (
    <div class="stack gap">
      <Card title="Umziehen" hueIndex={1}>
        <div class="rows"><Row class="at-import" name="Aus einer anderen App" sub="Finanzguru, Wallet, YNAB und andere" tile={<Tile art="g-umzug" />} onClick={() => open({ kind: "import" })} /></div>
      </Card>
      <Card title="Buchungen" hueIndex={6}>
        <div class="rows"><Row name="Kontoauszug einlesen" tile={<Tile art="dokumente" />} plain onClick={() => open({ kind: "connect", way: "file" })} /></div>
      </Card>
    </div>
  );
}

const REPO = "https://github.com/junkerderprovinz/cointriumph";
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
    { kind: "part", name: "Server", version: version(), hint: "Holt deine Buchungen ab und rechnet alles zusammen.", repoUrl: REPO },
    ...(build() ? [{ kind: "tool" as const, name: "SQLite", version: build()!.sqlite, hint: "Die Datenbank, in der deine Buchungen liegen.", repoUrl: "https://github.com/sqlite/sqlite" }] : []),
  ];
  const report = async () => {
    const text = await attempt(ask<string>("GET", "report"));
    if (text) saveFile("CoinTriumph Fehlerbericht.txt", "text/plain", text);
  };
  return (
    <div class="stack gap about">
      <InfoTile
        hueIndex={0}
        version={{ text: words.versionCard, name: "CoinTriumph", version: version(), repoUrl: REPO, route: "guide", guideUrl: `${REPO}#update`, state: update(), onCheck: look, onWhatsNew: () => open({ kind: "news" }), autoRefused: "In einem Container kann sich CoinTriumph nicht selbst austauschen." }}
        components={{ text: words.componentsCard, name: "CoinTriumph", rows: rows() }}
        help={{
          text: { title: "Hilfe", hint: "Der Fehlerbericht enthält das Protokoll und deine Einstellungen, aber keine Beträge, Namen oder Zugangsdaten.", report: "Hakt etwas, fehlt dir etwas oder hast du eine Idee? Schreib gern ein Issue auf GitHub oder eine E-Mail.", repoButton: "GitHub", mailButton: "E-Mail", mailSubject: "CoinTriumph", bugReport: "Fehlerbericht", bugReportSub: "Herunterladen" },
          repoUrl: REPO, repoGlyph: <Glyph name="IconGithub" size={24} />, mailAddress: "hello@halleluja.design", mailGlyph: <Art svg={MAIL_SVG} />, onBugReport: report, bugGlyph: <Glyph name="IconDiagnostics" size={24} />,
        }}
        about={{
          text: {
            title: "Über CoinTriumph",
            body: "CoinTriumph schmiede ich ganz allein, in meiner Freizeit, an einem Schreibtisch, der schon bessere Burgen gesehen hat. Ich bin ein einfacher Ritter ohne volle Schatzkammer und meine Apps bringen mir keinen einzigen Taler ein. Jede Zeile Code, jede Übersetzung und jeder gefixte Fehler entsteht in meinen freien Stunden.",
            coffee: "Leistet dir CoinTriumph treue Dienste, dann wirf deinem Ritter eine Münze zu. Das hilft mir wirklich, hält das Feuer in der Schmiede am Brennen und zahlt den Kaffee oder die Spezi. Je nach Laune.",
            coffeeButton: "Kaffee spendieren", paypalButton: "PayPal", cryptoButton: "Krypto",
          },
          onCoffee: visit("https://buymeacoffee.com/junkerderprovinz"), coffeeArt: <Art svg={COFFEE_BUTTON_SVG} />,
          onPaypal: visit("https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS"), paypalGlyph: <Glyph name="IconPayPal" size={24} />,
          onCrypto: visit("https://junkerderprovinz.github.io/junkerderprovinz/"), cryptoGlyph: <Glyph name="IconBitcoin" size={24} />,
        }}
      />
    </div>
  );
}

const NEWS = ["Konten bei Banken, Börsen und Wallets, dazu Bargeld von Hand", "Was bis zum Gehalt noch frei ist, gleich auf der Übersicht", "Verträge in jedem Rhythmus, mit Blick in die nächsten drei Monate", "Buchungen aufteilen und Erstattungen verrechnen", "Sparziele, Kredite mit Einmalzahlung und Sammlungen für alles, was zusammengehört"];
export const News = () => (
  <SheetFrame title="Neuigkeiten">
    <Card title="1.0.0" hueIndex={0}><ul class="news"><For each={NEWS}>{(n) => <li>{n}</li>}</For></ul></Card>
  </SheetFrame>
);
