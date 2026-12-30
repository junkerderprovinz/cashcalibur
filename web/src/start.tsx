import { Card } from "@glimstone/solid";
import { For, Match, Show, Switch, createSignal, untrack, type JSX } from "solid-js";
import { useBusy } from "./busy.ts";
import { allowed, cameBack, landed } from "./came-back.ts";
import { OPTIONAL } from "./catalog.ts";
import { ConnectSteps } from "./connect.tsx";
import { INCOME, firstWith } from "./data.ts";
import { Glyph } from "./glyph.tsx";
import { named, t } from "./i18n.ts";
import { Logo } from "./logo.tsx";
import { state } from "./state.ts";
import { open, setKi, tell } from "./store.ts";
import { Action, Facts, Hint, Picture, nav } from "./ui.tsx";

const Screen = (props: { title: string; hint?: string; glyph?: string; logo?: boolean; foot: JSX.Element; children: JSX.Element }) => (
  <div class="start glim-hue">
    <div class="start-body"><Show when={props.logo}><Logo alt="CashCalibur" size={104} /></Show><Show when={props.glyph}>{(glyph) => <span class="mark"><Glyph name={glyph()} size={36} /></span>}</Show><h1>{props.title}<Show when={props.hint}>{(tip) => <Hint tip={tip()} />}</Show></h1>{props.children}</div>
    <div class="start-foot">{props.foot}</div>
  </div>
);

/** Nothing leads back here once the questions are answered. */
const leave = (to: string) => { nav.replaced = true; location.replace(`#/${to}`); };

/** What an empty server asks before there is anything to show. */
export function Start() {
  const [step, setStep] = createSignal<"hello" | "bank" | "found" | "life" | "ki">(untrack(() => (state.categories.length ? "ki" : landed() ? "bank" : allowed() ? "found" : cameBack().trouble ? "bank" : "hello")));
  const [life, setLife] = createSignal<string[]>([]);
  const [bank, setBank] = createSignal(untrack(allowed) ?? "");
  const { busy, run } = useBusy();

  const connected = (name: string) => { setBank(name); setStep(state.banks.some((b) => b.name === name) ? "found" : "life"); };
  const facts = (): [string, JSX.Element][] => {
    const salary = state.upcoming.find((u) => u.category === INCOME && u.amount > 0);
    return [
      [t("Accounts"), String(state.accounts.filter((a) => a.bank === bank()).length)], [t("Contracts"), String(state.contracts.length + state.candidates.length)],
      ...(salary ? [[t("Salary"), t("on day {day} of each month", { day: Number(salary.day.slice(8)) })] as [string, JSX.Element]] : []),
    ];
  };
  const toggle = (name: string) => setLife(life().includes(name) ? life().filter((n) => n !== name) : [...life(), name]);
  const begin = () => run(async () => { if (await tell({ do: "start", categories: firstWith(life()) })) setStep("ki"); });
  const withoutKi = () => run(async () => { if (await setKi({ on: false })) leave("uebersicht"); });
  const withKi = () => {
    // Going to another page closes every window, so this one waits until that is done.
    addEventListener("hashchange", () => open({ kind: "ki-connect" }), { once: true });
    leave("einstellungen/ki");
  };
  return (
    <Switch>
      <Match when={step() === "hello"}>
        <Screen title={t("See at a glance what you can still spend.")} logo foot={<><Action label={t("Connect a bank")} glyph="IconLink" main wide onClick={() => setStep("bank")} /><Action label={t("Start without a bank")} glyph="IconForward" wide onClick={() => setStep("life")} /></>}>
          <p class="said">{t("Connect your bank and the app does the rest. It only reads and never transfers anything.")}</p>
        </Screen>
      </Match>
      <Match when={step() === "bank"}>
        <ConnectSteps landed={landed()} done={connected} frame={(p) => <Screen title={p().title!} hint={p().hint} foot={p().foot ?? <Action label={t("Back")} glyph="IconBack" wide onClick={() => (p().back ?? (() => setStep("hello")))()} />}>{p().body}</Screen>} />
      </Match>
      <Match when={step() === "found"}>
        <Screen title={t("Here's what I found")} foot={<Action label={t("That's right")} glyph="IconCheck" main wide onClick={() => setStep("life")} />}>
          <Card title={bank()} hueIndex={0}><Facts list={facts()} /></Card>
          <Show when={state.banks.find((b) => b.name === bank())?.loading}><p class="said">{t("More transactions are on their way. You can carry on in the meantime.")}</p></Show>
        </Screen>
      </Match>
      <Match when={step() === "life"}>
        <Screen title={t("Which of these do you need?")} foot={<Action label={life().length ? t("Continue") : t("None of these")} glyph="IconForward" main wide disabled={busy()} onClick={() => void begin()} />}>
          <p class="said">{t("Each of them gets a category of its own. You can also add them later.")}</p>
          <div class="picks life"><For each={OPTIONAL}>{(o) => <button type="button" aria-pressed={life().includes(o.name)} onClick={() => toggle(o.name)}><Picture art={o.art} /><b>{named(o.name)}</b><span>{o.ask}</span></button>}</For></div>
        </Screen>
      </Match>
      <Match when={step() === "ki"}>
        <Screen title={t("Would you like to add an AI?")} glyph="IconKi" foot={<><Action label={t("Continue without AI")} glyph="IconForward" main wide disabled={busy()} onClick={() => void withoutKi()} /><Action label={t("Set up an AI")} glyph="IconKi" wide onClick={withKi} /></>}>
          <p class="said">{t("It explains your month and answers questions. You need an AI server of your own or the key to an online service for that. You can also do this later.")}</p>
        </Screen>
      </Match>
    </Switch>
  );
}
