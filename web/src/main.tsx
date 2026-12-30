import { For, Match, Show, Switch, createEffect, createMemo, createSignal, on, onCleanup, onMount, untrack } from "solid-js";
import { render } from "solid-js/web";
import "@fontsource-variable/ibm-plex-sans/wght.css";
import "@glimstone/core/tokens.css";
import "@fontsource/bree-serif/latin-400.css";
import "./styles.css";
import "./motion.css";
import { hueVars } from "@glimstone/core";
import "./former-name.ts";
import { AccountPage, Worth } from "./account-pages.tsx";
import { Ask } from "./ask.tsx";
import { Bookings } from "./bookings.tsx";
import { thisMonth } from "./calendar.ts";
import { Contracts } from "./contracts.tsx";
import { Analysis, CategoryPage } from "./evaluation.tsx";
import { Arrived, Curtain, Invitation, Moved, Offline, Reauth, Renewing, SignInOrCode, Stranger } from "./gate.tsx";
import { Glyph } from "./glyph.tsx";
import { Goals } from "./goals.tsx";
import { shrink } from "./grow.ts";
import { Home } from "./home.tsx";
import { language, named, t } from "./i18n.ts";
import { Loans } from "./loan-pages.tsx";
import { Logo } from "./logo.tsx";
import "./look.ts";
import { arrive } from "./motion.ts";
import { PotPage } from "./pot.tsx";
import { ProjectPage, Projects } from "./projects.tsx";
import { keepHearing, tellLanguage, wasTapped } from "./push.ts";
import { sentence } from "./refusals.ts";
import { YearReview } from "./review.tsx";
import { SearchHead, SearchPage } from "./search-page.tsx";
import { Settings, settingName } from "./settings.tsx";
import { followShakes } from "./shake.ts";
import { Sheets } from "./sheets.tsx";
import { Start } from "./start.tsx";
import { followTabs, listen, set, signOut, state, sync, type Sheet } from "./state.ts";
import { listed, open, say } from "./store.ts";
import { Toast } from "./toast.tsx";
import { Action, WidthOf, accountName, go, nav, type Width } from "./ui.tsx";
import { HomeScreen } from "./widget.tsx";

const NAV = [
  ["uebersicht", t("Overview"), "IconDashboard"],
  ["buchungen", t("Transactions"), "IconViewList"],
  ["vermoegen", t("Accounts"), "IconWallet"],
  ["vertraege", t("Contracts"), "IconCalendar"],
  ["auswertung", t("Insights"), "IconPie"],
] as const;
const tabAt = (id: string) => NAV.findIndex((n) => n[0] === id);
const HOME_OF: Record<string, string> = { konto: "vermoegen", ziele: "uebersicht", kredite: "uebersicht", projekte: "auswertung", rueckblick: "auswertung", geldfluss: "auswertung", verlauf: "auswertung", fragen: "uebersicht", kasse: "uebersicht", einstellungen: "uebersicht" };
const parse = () => (location.hash.replace(/^#\/?/, "") || "uebersicht").split("/").map(decodeURIComponent);
/** Pages that lie one step below a tab, with their names. */
const BELOW: Record<string, () => string> = { ziele: () => t("Savings goals"), kredite: () => t("Loans"), projekte: () => t("Collections"), rueckblick: () => t("Your year {year}", { year: thisMonth().slice(0, 4) }), fragen: () => t("Questions"), kasse: () => t("Shared pot"), suche: () => t("Search|the page"), einstellungen: () => t("Settings") };
const PLUS: Record<string, { label: string; sheet: Sheet }> = {
  buchungen: { label: t("Add a transaction"), sheet: { kind: "add" } },
  uebersicht: { label: t("Add a transaction"), sheet: { kind: "add" } },
  vertraege: { label: t("Add a contract"), sheet: { kind: "add", monthly: true } },
  vermoegen: { label: t("Add an account"), sheet: { kind: "connect" } },
  ziele: { label: t("Create a savings goal"), sheet: { kind: "goal" } },
  kredite: { label: t("Add a loan"), sheet: { kind: "loan" } },
  projekte: { label: t("Create a collection"), sheet: { kind: "project" } },
};
/** What a wide window keeps at the foot of the rail. On a phone these open from the head of each page. */
const ASIDE = ["suche", "fragen", "einstellungen"];
if (!location.hash) history.replaceState(null, "", "#/uebersicht");
/** The message about a finished month leads to the overview with the review of that month, which is then no part of the address. */
function askedReview() {
  const [at, month] = parse();
  if (at !== "uebersicht" || !month) return;
  history.replaceState(null, "", "#/uebersicht");
  return month;
}

const VIEWS = ["auswertung", "geldfluss", "verlauf"];
/** The views of the evaluation share one page, so they share its place too. */
const pageOf = (key: string) => (VIEWS.includes(key) ? VIEWS[0] : key);
/** Which side a page comes from: tabs lie side by side, everything below them one step further in. */
function turn(from: string, to: string, back: boolean) {
  const [a, b] = [tabAt(from), tabAt(to)];
  if (a >= 0 && b >= 0) return b > a ? "next" : "prev";
  return back || b >= 0 ? "out" : "in";
}

function App(props: { width: Width }) {
  let view!: HTMLElement;
  const review = askedReview();
  const [path, setPath] = createSignal(parse());
  const top = () => path()[0];
  const sub = (): string | undefined => path()[1];
  const key = createMemo(() => path().join("/"));
  const place = createMemo(() => pageOf(key()));
  const wide = () => props.width !== "phone";

  const places = new Map<string, number>();
  const stack: string[] = [];
  let last = untrack(key);
  let way: string | undefined;
  // The search belongs to the tab it was opened from.
  const [asker, setAsker] = createSignal("uebersicht");
  const showReview = async (month?: string) => { if (month && await wasTapped(month)) open({ kind: "ki-month", month }); };
  const moved = () => { const month = askedReview(); follow(); void showReview(month); };
  const follow = () => {
    const next = parse();
    const to = next.join("/");
    const quiet = nav.replaced;
    nav.replaced = false;
    if (to === last) return;
    if (quiet) { last = to; return void setPath(next); }
    places.set(pageOf(last), view.scrollTop);
    const back = stack.at(-1) === to;
    if (back) stack.pop();
    else { stack.push(last); places.delete(pageOf(to)); }
    way = turn(last, to, back);
    if (next[0] === "suche" && !back && !(top() in BELOW)) setAsker(tab());
    last = to;
    set({ picked: [], sheet: null });
    setPath(next);
  };
  onMount(() => { addEventListener("hashchange", moved); void showReview(review); });
  onCleanup(() => removeEventListener("hashchange", moved));
  onCleanup(followShakes());
  createEffect(on(place, (at) => { view.scrollTop = places.get(at) ?? 0; }));
  arrive(() => view, key);
  createEffect(() => { if (!state.categories.length && top() !== "start") { nav.replaced = true; location.replace("#/start"); } });

  const homeOf = () => (top() === "suche" ? asker() : HOME_OF[top()]);
  const tab = () => homeOf() ?? top();
  const aside = () => wide() && ASIDE.includes(top());
  const here = () => (aside() ? top() : tab());
  // How far the light of the bar has to slide, counted from the tab before.
  const lit = createMemo<{ now: number; from: number }>((was) => { const now = tabAt(here()); return now === was.now ? was : { now, from: now < 0 || was.now < 0 ? 0 : was.now - now }; }, { now: untrack(() => tabAt(here())), from: 0 });
  const isHome = () => top() === "startbildschirm";
  const isStart = () => top() === "start" || isHome();
  const deep = () => !!sub() && !(wide() && top() === "einstellungen");
  const nested = () => deep() || top() in BELOW;
  const full = () => top() === "fragen" || top() === "rueckblick";
  const title = () => {
    if (top() === "einstellungen") return (!wide() && settingName(sub())) || t("Settings");
    if (top() === "konto") return accountName(sub()!) || t("Accounts");
    if (top() === "projekte" && sub()) return state.projects.find((p) => p.id === sub())?.name ?? BELOW.projekte();
    return (sub() && named(sub()!)) ?? BELOW[top()]?.() ?? NAV[tabAt(tab())]?.[1] ?? "";
  };
  const up = () => (deep() ? (top() === "konto" ? "vermoegen" : top()) : (homeOf() ?? "uebersicht"));
  const above = () => BELOW[up()]?.() ?? NAV[tabAt(up())]?.[1];
  const climb = () => (top() === "konto" ? shrink(() => go(up())) : go(up()));
  const leave = () => (stack.length ? history.back() : go(up()));
  const back = () => (top() === "konto" ? shrink(leave) : leave());
  const plus = () => (deep() && top() === "projekte" ? undefined : PLUS[top()]);
  const search = () => { set({ seek: "" }); go("suche"); };
  const asks = () => state.ki.on && state.ki.ask;

  const press = (id: string) => {
    if (id === "buchungen") set({ find: "", ...(Object.values(state.filter).some(Boolean) && { filter: {} }) });
    if (key() === id) view.scrollTo({ top: 0, behavior: "smooth" });
  };
  const links = () => (
    <For each={NAV}>
      {([id, name, glyph], i) => (
        <a href={`#/${id}`} aria-label={name} title={wide() ? undefined : name} aria-current={here() === id ? "page" : undefined} class="glim-hue" data-slides={here() === id && lit().from ? "" : undefined} style={{ ...hueVars(i()), "--from": lit().from, "--row": wide() ? 0 : 1 }} onClick={() => press(id)}>
          <Glyph name={glyph} size={22} /><span>{name}</span>
        </a>
      )}
    </For>
  );
  const beside = (id: string, name: string, glyph: string, i: number, onClick = () => go(id)) => (
    <button type="button" class="glim-hue" aria-current={here() === id ? "page" : undefined} style={hueVars(NAV.length + i)} onClick={onClick}><Glyph name={glyph} size={22} /><span>{name}</span></button>
  );
  // Read once for each page, so one that is about to go never sees the address of the next.
  const page = () => untrack(() => {
    const id = sub();
    switch (top()) {
      case "start": return <Start />;
      case "startbildschirm": return <HomeScreen />;
      case "buchungen": return <Bookings />;
      case "auswertung": return id ? <CategoryPage name={id} /> : <Analysis view={top()} />;
      case "geldfluss": case "verlauf": return <Analysis view={top()} />;
      case "vertraege": return <Contracts />;
      case "vermoegen": return <Worth />;
      case "konto": return <AccountPage id={id!} />;
      case "ziele": return <Goals />;
      case "kredite": return <Loans />;
      case "projekte": return id ? <ProjectPage id={id} /> : <Projects />;
      case "rueckblick": return <YearReview />;
      case "fragen": return <Ask />;
      case "suche": return <SearchPage />;
      case "kasse": return <PotPage />;
      case "einstellungen": return <Settings page={wide() ? sub() : id} />;
      default: return <Home />;
    }
  });
  return (
    <WidthOf.Provider value={() => props.width}>
      <div class="app" data-w={props.width} style={hueVars(Math.max(0, tabAt(tab())))}>
        <Show when={wide() && !isStart()}><nav class="rail" aria-label={t("Sections")}>
          <a class="brand" href="#/uebersicht" aria-label={t("CashCalibur, go to the overview")} onClick={() => press("uebersicht")}><Logo /><b>CashCalibur</b></a>
          <Show when={plus() ?? PLUS.uebersicht} keyed>{(p) => <button type="button" class="btn main glim-hue" title={props.width === "tablet" ? p.label : undefined} onClick={() => open(p.sheet)}><Glyph name="IconAdd" size={16} /><span class="lb">{p.label}</span></button>}</Show>
          {links()}
          <div class="rail-foot">
            {beside("suche", t("Search"), "IconSearch", 0, search)}
            <Show when={asks()}>{beside("fragen", t("Ask the AI"), "IconKi", 1)}</Show>
            {beside("einstellungen", t("Settings"), "IconGear", 2)}
            <Show when={state.locked}><button type="button" onClick={() => void signOut()}><Glyph name="IconSignOut" size={22} /><span>{t("Sign out")}</span></button></Show>
          </div>
        </nav></Show>
        <div class="body" inert={!!state.sheet}>
          <Switch>
            <Match when={isStart()}>{null}</Match>
            <Match when={wide() && top() === "suche"}><header class="top"><SearchHead /></header></Match>
            <Match when={wide() && nested() && !aside()}>
              <header class="top trail"><button type="button" onClick={climb}>{above()}</button><Glyph name="IconForward" size={14} /><h1>{title()}</h1></header>
            </Match>
            <Match when={wide()}><h1 class="glim-sr-only">{title()}</h1></Match>
            <Match when={true}><header class="top">
              <Show when={nested()} fallback={<Logo class="top-mark" />}><button type="button" class="icon" aria-label={t("Back")} title={t("Back")} onClick={back}><Glyph name="IconBack" size={20} /></button></Show>
              <Show when={top() === "suche"} fallback={<h1>{title()}</h1>}><SearchHead /></Show>
              <Show when={!nested()}><button type="button" class="icon" aria-label={t("Search")} title={t("Search")} onClick={search}><Glyph name="IconSearch" size={22} /></button></Show>
              <Show when={asks() && !nested()}><button type="button" class="icon" aria-label={t("Ask the AI")} title={t("Ask the AI")} onClick={() => go("fragen")}><Glyph name="IconKi" size={22} /></button></Show>
              <Show when={!nested()}><button type="button" class="icon" aria-label={t("Settings")} title={t("Settings")} onClick={() => go("einstellungen")}><Glyph name="IconGear" size={22} /></button></Show>
            </header></Match>
          </Switch>
          <main ref={view} class={isHome() ? "view flush" : full() ? "view fill" : !wide() && plus() ? "view room" : "view"}>
            <Show when={wide() && top() === "einstellungen" ? top() : place()} keyed>{(_) => <div class="page" data-way={way}>{page()}</div>}</Show>
          </main>
          <Show when={!wide() && !state.picked.length && plus()}>{(p) => <button type="button" class="fab glim-hue" aria-label={p().label} title={p().label} onClick={() => open(p().sheet)}><Glyph name="IconAdd" size={24} /></button>}</Show>
          <Show when={state.picked.length > 0} fallback={<Show when={!wide() && !isStart() && !full()}><nav class="bottom" aria-label={t("Sections")}>{links()}</nav></Show>}>
            <div class="bottom picking glim-hue">
              <span class="count">{t("{n} selected", { n: state.picked.length })}</span>
              <Action label={t("All")} glyph="IconSelectAll" onClick={() => set({ picked: state.bookings.filter(listed).map((b) => b.id) })} />
              <Action label={t("Categorise")} glyph="IconPie" main onClick={() => open({ kind: "bulk" })} />
              <button type="button" class="icon" aria-label={t("Clear the selection")} title={t("Clear the selection")} onClick={() => set({ picked: [] })}><Glyph name="IconClose" size={18} /></button>
            </div>
          </Show>
        </div>
        <Sheets />
        <Toast width={props.width} up={!wide() && !!plus()} />
      </div>
    </WidthOf.Provider>
  );
}

const widthNow = (): Width => (innerWidth < 700 ? "phone" : innerWidth < 1000 ? "tablet" : "desk");
function Root() {
  const [width, setWidth] = createSignal(widthNow());
  const [code, setCode] = createSignal<string>();
  const sized = () => setWidth(widthNow());
  const invited = () => { const [at, given] = parse(); setCode(at === "einladung" ? given : undefined); };
  invited();
  addEventListener("resize", sized);
  addEventListener("hashchange", invited);
  void sync();
  const late = setTimeout(() => state.stage === "loading" && set({ stage: "offline" }), 6000);
  onCleanup(() => clearTimeout(late));
  createEffect(() => { if (state.stage === "ready") onCleanup(listen(() => say(sentence("offline")), keepHearing)); });
  createEffect(on([() => state.stage, () => state.locked], ([stage]) => { if (stage === "ready") keepHearing(); }));
  return (
    <div class="bare">
      <Switch>
        <Match when={code()}>{(c) => <Invitation code={c()} />}</Match>
        <Match when={state.stage === "ready"}><Curtain><Arrived><App width={width()} /></Arrived><Reauth /></Curtain></Match>
        <Match when={state.stage === "locked"}><SignInOrCode /></Match>
        <Match when={state.stage === "moved"}><Moved /></Match>
        <Match when={state.stage === "renewing"}><Renewing /></Match>
        <Match when={state.stage === "offline"}><Offline /></Match>
        <Match when={state.stage === "stranger"}><Stranger /></Match>
      </Switch>
    </div>
  );
}
document.documentElement.lang = language;
void tellLanguage().catch(() => undefined);
followTabs();
render(() => <Root />, document.getElementById("root")!);
if (import.meta.env.PROD) void navigator.serviceWorker?.register("/sw.js");
