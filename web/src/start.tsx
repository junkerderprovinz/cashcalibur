import { Card } from "@glimstone/solid";
import { For, Match, Show, Switch, createSignal, untrack, type JSX } from "solid-js";
import { useBusy } from "./busy.ts";
import { allowed, cameBack, landed } from "./came-back.ts";
import { OPTIONAL } from "./catalog.ts";
import { ConnectSteps } from "./connect.tsx";
import { INCOME, firstWith } from "./data.ts";
import { Glyph } from "./glyph.tsx";
import { state } from "./state.ts";
import { open, setKi, tell } from "./store.ts";
import { Action, Facts, Hint, Picture, nav } from "./ui.tsx";

const Screen = (props: { title: string; hint?: string; glyph?: string; logo?: boolean; foot: JSX.Element; children: JSX.Element }) => (
  <div class="start glim-hue">
    <div class="start-body"><Show when={props.logo}><img src="/icons/logo.svg" alt="CashCalibur" width="104" height="104" /></Show><Show when={props.glyph}>{(glyph) => <span class="mark"><Glyph name={glyph()} size={36} /></span>}</Show><h1>{props.title}<Show when={props.hint}>{(tip) => <Hint tip={tip()} />}</Show></h1>{props.children}</div>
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
      ["Konten", String(state.accounts.filter((a) => a.bank === bank()).length)], ["Verträge", String(state.contracts.length + state.candidates.length)],
      ...(salary ? [["Gehalt", `am ${Number(salary.day.slice(8))}. jeden Monats`] as [string, JSX.Element]] : []),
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
        <Screen title="Sieh auf einen Blick, was du noch ausgeben kannst." logo foot={<><Action label="Bank verbinden" glyph="IconLink" main wide onClick={() => setStep("bank")} /><Action label="Ohne Bank starten" glyph="IconForward" wide onClick={() => setStep("life")} /></>}>
          <p class="said">Verbinde deine Bank, den Rest macht die App. Sie liest nur mit und überweist nichts.</p>
        </Screen>
      </Match>
      <Match when={step() === "bank"}>
        <ConnectSteps landed={landed()} done={connected} frame={(p) => <Screen title={p().title!} hint={p().hint} foot={p().foot ?? <Action label="Zurück" glyph="IconBack" wide onClick={() => (p().back ?? (() => setStep("hello")))()} />}>{p().body}</Screen>} />
      </Match>
      <Match when={step() === "found"}>
        <Screen title="Das habe ich gefunden" foot={<Action label="Stimmt so" glyph="IconCheck" main wide onClick={() => setStep("life")} />}>
          <Card title={bank()} hueIndex={0}><Facts list={facts()} /></Card>
          <Show when={state.banks.find((b) => b.name === bank())?.loading}><p class="said">Es kommen noch Buchungen nach. Du kannst trotzdem schon weitermachen.</p></Show>
        </Screen>
      </Match>
      <Match when={step() === "life"}>
        <Screen title="Was davon brauchst du?" foot={<Action label={life().length ? "Weiter" : "Nichts davon"} glyph="IconForward" main wide disabled={busy()} onClick={() => void begin()} />}>
          <p class="said">Dafür legen wir gleich eigene Kategorien an. Du kannst sie auch später noch dazunehmen.</p>
          <div class="picks life"><For each={OPTIONAL}>{(o) => <button type="button" aria-pressed={life().includes(o.name)} onClick={() => toggle(o.name)}><Picture art={o.art} /><b>{o.name}</b><span>{o.ask}</span></button>}</For></div>
        </Screen>
      </Match>
      <Match when={step() === "ki"}>
        <Screen title="Möchtest du eine KI dazunehmen?" glyph="IconKi" foot={<><Action label="Ohne KI weiter" glyph="IconForward" main wide disabled={busy()} onClick={() => void withoutKi()} /><Action label="KI einrichten" glyph="IconKi" wide onClick={withKi} /></>}>
          <p class="said">Sie erklärt dir deinen Monat und beantwortet Fragen. Du brauchst dafür einen eigenen KI-Server oder den Schlüssel eines Online-Dienstes. Das geht auch später.</p>
        </Screen>
      </Match>
    </Switch>
  );
}
