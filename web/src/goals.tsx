import { For, Show, createSignal, untrack, type Accessor } from "solid-js";
import { Card } from "@glimstone/solid";
import { Select } from "@glimstone/solid/Select";
import { useBusy } from "./busy.ts";
import { finished, thisMonth } from "./calendar.ts";
import { ArtGrid, guess } from "./categories.tsx";
import type { Feed, Goal } from "./data.ts";
import { AmountInput, Field, SymbolButton, euroInput } from "./fields.tsx";
import { flowOf } from "./flows.ts";
import { euros, farMonth, money, plainAmount, toNumber } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { burst } from "./motion.ts";
import { monthRange } from "./periods.ts";
import { monthAfter } from "./rhythm.ts";
import { spareOf, standing, withFeeds, type Standing } from "./standing.ts";
import { state } from "./state.ts";
import { active, close, closeWithout, isDepot, open, prefer, say, tell, typeOf } from "./store.ts";
import { Portrait, ThingRow } from "./things.tsx";
import { Action, Bar, Facts, Hero, Picture, Row, Seg, SheetFrame, Tile, accountName, saveFoot, steps, type FrameParts } from "./ui.tsx";

const cents = (n: number) => Math.round(n * 100) / 100;
const typedNumber = (text: string) => toNumber(text || "0") || 0;
/** An amount as somebody would type it. */
const short = (n: number) => plainAmount(n).replace(",00", "");
const done = (g: Goal) => g.saved >= g.target;
export const goalEnd = (g: Pick<Goal, "target" | "saved" | "monthly">) => (g.monthly > 0 ? monthAfter(thisMonth(), Math.ceil((g.target - g.saved) / g.monthly)) : null);
export function goalLine(g: Goal) {
  const end = goalEnd(g);
  return done(g) ? "geschafft" : end ? `fertig im ${farMonth(end)}` : "ohne festen Betrag im Monat";
}
/** What lies on an account and is not meant for a goal yet. */
const unplanned = (account: string, but?: string) => cents((state.accounts.find((a) => a.id === account)?.balance ?? 0) - state.goals.filter((g) => g.account === account && g.id !== but).reduce((s, g) => s + g.saved, 0));
const putGoal = (goal: Omit<Goal, "id"> & { id: string | null }) => tell({ do: "putGoal", goal });
const canHold = () => active().filter((a) => !a.coins && !isDepot(a));

export const GoalRow = (props: { g: Goal }) => <ThingRow art={props.g.art} name={props.g.name} sub={goalLine(props.g)} value={euros(props.g.saved)} under={`von ${euros(props.g.target)}`} share={props.g.saved / props.g.target} onClick={() => open({ kind: "goal", id: props.g.id })} />;

/** What the assistant would put aside on top: half of what an ordinary month leaves, for the goal that is closest. */
export function savingIdea() {
  if (!state.ki.on || !state.ki.saving || state.seen.includes("sparen")) return null;
  const past = finished();
  if (!past.length) return null;
  const over = past.reduce((s, m) => s + flowOf(monthRange(m)).left, 0) / past.length;
  const more = Math.min(80, Math.floor(over / 20) * 10);
  const g = state.goals.filter((x) => !done(x) && x.monthly > 0).sort((a, b) => a.target - a.saved - (b.target - b.saved))[0];
  if (!g || more < 10) return null;
  const end = goalEnd({ ...g, monthly: g.monthly + more })!;
  return end === goalEnd(g) ? null : { g, more, over, end };
}

export function Goals() {
  const { busy, run } = useBusy();
  const saved = () => state.goals.reduce((s, g) => s + g.saved, 0);
  const target = () => state.goals.reduce((s, g) => s + g.target, 0);
  const monthly = () => state.goals.filter((g) => !done(g)).reduce((s, g) => s + g.monthly, 0);
  const spare = () => [...new Set(state.goals.map((g) => g.account))].map((id) => ({ id, rest: unplanned(id) })).filter((x) => x.rest > 0);
  const closeIdea = () => prefer({ seen: [...state.seen, "sparen"] });
  const follow = ({ g, more }: NonNullable<ReturnType<typeof savingIdea>>) => run(async () => {
    if (!(await putGoal({ ...g, monthly: g.monthly + more }))) return;
    await closeIdea();
    say(`Für ${g.name} sind jetzt ${euros(g.monthly + more)} im Monat eingeplant.`);
  });
  return (
    <Show when={state.goals.length} fallback={<div class="blank glim-hue"><Portrait art="z-zielscheibe" /><h2>Worauf sparst du?</h2><p class="said">Gib deinem Ersparten ein Ziel. Dann siehst du, wie viel noch fehlt und wann du es geschafft hast.</p><Action label="Erstes Sparziel anlegen" glyph="IconAdd" main onClick={() => open({ kind: "goal" })} /></div>}>
      <div class="grid two">
        <div class="stack">
          <Hero label="Für deine Ziele zurückgelegt" value={saved()} format={money}>
            <span class="hero-line">von {euros(target())}{monthly() > 0 && `, jeden Monat kommen ${euros(monthly())} dazu`}</span>
            <Bar share={saved() / target()} />
          </Hero>
          <For each={spare()}>{(x) => <p class="from center">Auf {accountName(x.id)} liegen noch {euros(x.rest)} ohne Ziel.</p>}</For>
        </div>
        <div class="stack gap">
          <Card title="Deine Sparziele" hint="Dein Geld bleibt auf dem Konto. Die App merkt sich nur, wie viel davon wofür gedacht ist." hueIndex={3}>
            <div class="rows"><For each={state.goals}>{(g) => <GoalRow g={g} />}</For></div>
          </Card>
          <Show when={savingIdea()}>
            {(idea) => (
              <Card title="Vorschlag deiner KI" hueIndex={4}>
                <p class="said">In einem normalen Monat bleiben dir etwa {euros(idea().over)} übrig. Mit {euros(idea().more)} mehr wäre {idea().g.name} schon im {farMonth(idea().end)} geschafft.</p>
                <div class="acts">
                  <Action label="Nein danke" glyph="IconClose" onClick={closeIdea} />
                  <Action label="Übernehmen" glyph="IconCheck" main disabled={busy()} onClick={() => follow(idea())} />
                </div>
              </Card>
            )}
          </Show>
        </div>
      </div>
    </Show>
  );
}

/** The step in a recurring booking's window that says which goal it adds to. */
export function goalStep(s: Standing, done: () => void): FrameParts {
  const list = () => state.goals.filter((g) => g.account === s.lands);
  const line = (g: Goal) => { const f = g.feeds?.find((x) => x.key === s.key); return f ? `bekommt ${euros(f.amount)} im Monat` : goalLine(g); };
  return {
    at: "goal", back: done, foot: <Action label="Zurück" glyph="IconBack" onClick={done} />,
    body: (
      <div class="stack">
        <p class="said">{list().length ? `Zu welchem Sparziel soll ${s.name} jeden Monat zählen?` : `Auf ${accountName(s.lands)} liegt noch kein Sparziel.`}</p>
        <div class="rows"><For each={list()}>{(g) => <Row class="thing" name={g.name} sub={line(g)} tile={<span class="tile art" aria-hidden="true"><Picture art={g.art} /></span>} onClick={() => open({ kind: "goal", id: g.id, feed: s.key })} />}</For></div>
        <Show when={!list().length}><Action label="Sparziel anlegen" glyph="IconAdd" wide onClick={() => open({ kind: "goal" })} /></Show>
      </div>
    ),
  };
}

export function GoalWindow(props: { id?: string; feed?: string }) {
  const id = untrack(() => props.id);
  if (!id) return <GoalSteps />;
  const goal = () => state.goals.find((g) => g.id === id);
  closeWithout(goal);
  return <Show when={goal()}>{(g) => <GoalSteps old={g} feed={props.feed} />}</Show>;
}
type Step = "view" | "form" | "art" | "money" | "feed" | "feedsum";

function GoalSteps(props: { old?: Accessor<Goal>; feed?: string }) {
  const { old, feed } = untrack(() => ({ old: props.old, feed: props.feed }));
  const start = untrack(() => old?.());
  const { busy, run } = useBusy();
  const streams = () => (old ? standing().filter((s) => s.lands === old().account) : []);
  const [step, setStep] = createSignal<Step>(!start ? "form" : untrack(streams).some((s) => s.key === feed) ? "feedsum" : "view");
  const [key, setKey] = createSignal(feed);
  const [name, setName] = createSignal(start?.name ?? "");
  const [art, setArt] = createSignal(start?.art);
  const [target, setTarget] = createSignal(start ? short(start.target) : "");
  const [monthly, setMonthly] = createSignal(start?.monthly ? short(start.monthly) : "");
  const [account, setAccount] = createSignal(start?.account ?? untrack(canHold).find((a) => typeOf(a) === "sparen")?.id ?? untrack(canHold)[0]?.id ?? "");
  const shown = () => art() ?? guess(name()) ?? "z-zielscheibe";
  const view = () => setStep("view");
  const goal = () => ({ target: typedNumber(target()), monthly: typedNumber(monthly()), saved: old?.().saved ?? 0 });
  const end = () => (goal().target > goal().saved ? goalEnd(goal()) : null);
  const fed = () => !!old?.().feeds?.length && old().account === account();
  const feedOn = async (feeds: Feed[]) => {
    const { monthly } = withFeeds(feeds);
    if (!(await putGoal({ ...old!(), ...withFeeds(feeds) }))) return false;
    setMonthly(monthly ? short(monthly) : "");
    return true;
  };
  const cheer = () => setTimeout(() => burst(document.querySelector(".sheet .portrait")), 80);

  const save = () => run(async () => {
    const next = { name: name().trim(), art: shown(), account: account(), ...goal(), ...(fed() ? { monthly: old!().monthly, feeds: old!().feeds } : {}) };
    if (!(await putGoal({ ...next, id: start?.id ?? null }))) return;
    if (start) view(); else close();
    say(start ? `${next.name} ist gespeichert.` : `${next.name} ist angelegt.`);
  });
  const drop = () => run(async () => {
    const gone = old!().name;
    if (await tell({ do: "deleteGoal", id: start!.id })) { close(); say(`${gone} ist gelöscht. Das Geld bleibt auf dem Konto.`); }
  });
  const formBody = () => (
    <div class="stack">
      <SymbolButton art={shown()} onClick={() => setStep("art")} />
      <Field label="Name" hint="Name, etwa Urlaub am Meer" value={name()} onChange={setName} />
      <Field label="€ insgesamt" hint="So viel brauchst du, in €" value={target()} onChange={setTarget} clean={euroInput} number />
      <Show when={fed()} fallback={<Field label="€ jeden Monat" hint="Jeden Monat, in €" value={monthly()} onChange={setMonthly} clean={euroInput} number />}><p class="from center">Jeden Monat kommen {euros(old!().monthly)} aus deinen Buchungen dazu.</p></Show>
      <Show when={canHold().length > 1}><Select label="Konto" hideLabel width="fill" options={canHold().map((a) => ({ value: a.id, label: `Liegt auf ${a.name}`, glyph: () => <Glyph name="IconWallet" size={16} /> }))} value={account()} onChange={setAccount} /></Show>
      <Show when={end()}>{(end) => <p class="note ok" role="status">Damit hast du es im {farMonth(end())} geschafft.</p>}</Show>
      <Show when={start}><Action label="Sparziel löschen" ask="Wirklich löschen?" glyph="IconTrash" wide disabled={busy()} onClick={drop} /></Show>
    </div>
  );

  function moneyStep(): FrameParts {
    const [way, setWay] = createSignal("in");
    const [sum, setSum] = createSignal("");
    const n = () => typedNumber(sum());
    const most = () => (way() === "in" ? Math.max(0, unplanned(old!().account)) : old!().saved);
    const move = () => run(async () => {
      const [into, amount] = [way() === "in", n()];
      if (!(await tell({ do: "payIn", id: start!.id, amount: into ? amount : -amount }))) return;
      view();
      if (into) cheer();
      say(into ? `${money(amount)} gehören jetzt zu ${old!().name}.` : `${money(amount)} sind wieder frei.`);
    });
    return {
      back: view,
      foot: <><Action label="Zurück" glyph="IconBack" onClick={view} /><Action label={way() === "in" ? "Dazulegen" : "Herausnehmen"} glyph="IconCheck" main disabled={!(n() > 0) || n() > most() || busy()} onClick={move} /></>,
      body: (
        <div class="stack">
          <Seg label="Richtung" items={[["in", "Dazulegen"], ["out", "Herausnehmen"]]} value={way()} onChange={setWay} />
          <AmountInput label="Betrag" focus value={sum()} onChange={setSum} />
          <p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{way() === "in" ? `Auf ${accountName(old!().account)} sind noch ${money(most())} frei` : `In diesem Ziel liegen ${money(most())}`}</p>
          <p class="from center">Auf dem Konto selbst ändert sich nichts.</p>
        </div>
      ),
    };
  }
  function feedStep(): FrameParts {
    const under = (s: Standing) => (old!().feeds?.some((f) => f.key === s.key) ? "zählt schon mit" : `${euros(spareOf(s))} noch frei`);
    return {
      title: "Wiederkehrende Buchung", back: view, foot: <Action label="Zurück" glyph="IconBack" onClick={view} />,
      body: (
        <div class="stack">
          <p class="said">{streams().length ? `Was davon soll jeden Monat zu ${old!().name} zählen?` : `Auf ${accountName(old!().account)} landet noch nichts, das sich jeden Monat wiederholt. Sobald ein Betrag dreimal gleich angekommen ist, kannst du ihn hier wählen.`}</p>
          <div class="rows"><For each={streams()}>{(s) => <Row name={s.name} sub={s.way} tile={<Tile art="z-abo" />} value={money(s.amount)} under={under(s)} onClick={() => { setKey(s.key); setStep("feedsum"); }} />}</For></div>
        </div>
      ),
    };
  }
  function shareStep(): FrameParts {
    const chosen = streams().find((s) => s.key === key())!;
    const before = old!().feeds?.find((f) => f.key === chosen.key)?.amount;
    const most = () => spareOf(chosen, start!.id);
    const [text, setText] = createSignal(short(before ?? Math.min(most(), chosen.amount)));
    const n = () => typedNumber(text());
    const back = () => setStep(feed ? "view" : "feed");
    const put = () => run(async () => {
      const amount = n();
      if (!(await feedOn([...(old!().feeds ?? []).filter((f) => f.key !== chosen.key), { key: chosen.key, amount }]))) return;
      view();
      cheer();
      say(`Jeden Monat zählen jetzt ${money(amount)} davon zu ${old!().name}.`);
    });
    return {
      back, foot: <><Action label="Zurück" glyph="IconBack" onClick={back} /><Action label="Zuordnen" glyph="IconCheck" main disabled={!(n() > 0) || n() > most() || busy()} onClick={put} /></>,
      body: (
        <div class="stack">
          <Row name={chosen.name} sub={chosen.way} tile={<Tile art="z-abo" />} value={money(chosen.amount)} under="jeden Monat" />
          <AmountInput label="Betrag für dieses Ziel" focus value={text()} onChange={setText} />
          <p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{most() < chosen.amount ? `Davon sind noch ${money(most())} frei` : "So viel davon zählt zu diesem Ziel"}</p>
        </div>
      ),
    };
  }
  const viewBody = () => {
    const g = old!;
    const facts = (): [string, string][] => { const end = goalEnd(g()); return [["Fehlt noch", money(g().target - g().saved)], ["Jeden Monat", g().monthly ? money(g().monthly) : "nichts eingeplant"], ["Fertig", end ? farMonth(end) : "offen"], ["Liegt auf", accountName(g().account)]]; };
    const unlink = (key: string) => run(async () => {
      if (await feedOn(g().feeds!.filter((x) => x.key !== key))) say("Die Buchung zählt nicht mehr zu diesem Ziel.");
    });
    return (
      <div class="stack">
        <Portrait art={g().art} name={g().name} />
        <div class="head"><p class="big glim-num">{money(g().saved)}</p><p class="quiet">von {euros(g().target)}</p></div>
        <Bar share={g().saved / g().target} />
        <Show when={done(g())} fallback={<Facts list={facts()} />}><p class="note ok">Geschafft! Das Geld für {g().name} ist zusammen.</p></Show>
        <Action label="Geld dazulegen oder herausnehmen" glyph="IconCoins" main wide onClick={() => setStep("money")} />
        <div class="rows">
          <For each={g().feeds}>
            {(f) => {
              const s = () => streams().find((x) => x.key === f.key);
              const called = () => s()?.name ?? f.key.split("|")[0];
              return <Row name={called()} sub={`${money(f.amount)} jeden Monat${s()?.way ? `, ${s()!.way}` : ""}`} tile={<Tile art="z-abo" />} end={<button type="button" class="icon" aria-label={`${called()} nicht mehr zuordnen`} title="Nicht mehr zuordnen" disabled={busy()} onClick={() => unlink(f.key)}><Glyph name="IconUnlink" size={18} /></button>} />;
            }}
          </For>
          <Show when={!done(g())}><Row class="at-feed" name="Wiederkehrende Buchung" sub="Zählt jeden Monat von selbst dazu" tile={<Tile art="z-abo" />} onClick={() => setStep("feed")} /></Show>
        </div>
      </div>
    );
  };
  const parts = steps(step, (at): FrameParts => {
    switch (at) {
      case "art": return { title: "Bild wählen", back: () => setStep("form"), body: <ArtGrid value={shown()} onPick={(a) => { setArt(a); setStep("form"); }} hint="Zum Beispiel Urlaub oder Auto" /> };
      case "form": return { title: start ? "Sparziel bearbeiten" : "Neues Sparziel", back: start && view, body: formBody(), foot: saveFoot(start ? "Speichern" : "Anlegen", save, () => !name().trim() || !(goal().target > 0) || !account() || busy(), start ? "IconSave" : "IconCheck") };
      case "money": return moneyStep();
      case "feed": return feedStep();
      case "feedsum": return shareStep();
      case "view": return { body: viewBody(), foot: <><Action label="Schließen" glyph="IconClose" onClick={close} /><Action label="Bearbeiten" glyph="IconPencil" onClick={() => setStep("form")} /></> };
    }
  });
  return <SheetFrame steady title={parts().title ?? old!().name} at={step()} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
