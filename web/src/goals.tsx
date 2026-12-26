import { For, Show, createSignal, untrack, type Accessor } from "solid-js";
import { Card } from "@glimstone/solid";
import { Select } from "@glimstone/solid/Select";
import { confirmed } from "./access.ts";
import { useBusy } from "./busy.ts";
import { finished } from "./calendar.ts";
import { ArtGrid, guess } from "./categories.tsx";
import type { Feed, Goal } from "./data.ts";
import { Face } from "./face.tsx";
import { AmountInput, Field, SymbolButton, amountOnly } from "./fields.tsx";
import { flowOf } from "./flows.ts";
import { asTyped, currencySign, euros, farMonth, money, shortDay, toNumber } from "./format.ts";
import { Glad } from "./glad.tsx";
import { Glyph } from "./glyph.tsx";
import { done, goalEnd, goalLine, inside, isOwner, onceReached, ownTarget, savers, unplanned } from "./goal-end.ts";
import { onlyChanges } from "./merge.ts";
import { burst } from "./motion.ts";
import { Seers, ShareRow, turned } from "./people.tsx";
import { monthRange } from "./periods.ts";
import { ownFigure } from "./persons.ts";
import { nameFor } from "./pot.ts";
import { everyday } from "./sorts.ts";
import { arriving, canFeed, holders, isLoose, keepsFeeds, lastFor, spareOf, standing, stillComes, withFeeds, type Standing } from "./standing.ts";
import { act, state } from "./state.ts";
import { attempt, close, closeWithout, inTurn, isMine, open, prefer, say, sayDone, tell } from "./store.ts";
import { Portrait, ThingRow } from "./things.tsx";
import { Action, Bar, Drop, Facts, Hero, Picture, Row, Seg, SheetFrame, Shut, Tile, accountName, saveFoot, steps, type FrameParts } from "./ui.tsx";

type NewGoal = Omit<Goal, "id"> & { id: string | null; shared?: string[] };
const putGoal = (goal: NewGoal) => tell({ do: "putGoal", goal });
const shareGoal = (id: string, with_: string[]) => attempt(confirmed(() => act({ do: "shareGoal", id, with: with_ })).then(() => true));
/** Those who see a goal of one's own because they see its account. */
const seeing = (account: string | null) => state.accounts.find((a) => a.id === account)?.shared ?? [];
/** Has somebody save for a goal too. Whoever could see it until then comes along. */
const addSaver = (id: string, person: string) => inTurn(async () => {
  const g = state.goals.find((x) => x.id === id);
  return g && shareGoal(id, [...new Set([...(g.joint ? savers(g) : seeing(g.account)), person])]);
});
const dropSaver = (id: string, person: string) => inTurn(async () => {
  const g = state.goals.find((x) => x.id === id);
  return g && shareGoal(id, savers(g).filter((x) => x !== person));
});

export const GoalRow = (props: { g: Goal }) => <ThingRow art={props.g.art} name={props.g.name} sub={goalLine(props.g)} value={euros(inside(props.g))} under={`von ${euros(props.g.target)}`} share={inside(props.g) / props.g.target} onClick={() => open({ kind: "goal", id: props.g.id })} />;

/** What the assistant would put aside on top: half of what an ordinary month leaves, for the goal that is closest. */
export function savingIdea() {
  if (!state.ki.on || !state.ki.saving || state.seen.includes("sparen")) return null;
  const past = finished();
  if (!past.length) return null;
  const over = past.reduce((s, m) => s + flowOf(monthRange(m)).left, 0) / past.length;
  const more = Math.min(80, Math.floor(over / 20) * 10);
  const g = state.goals.filter((x) => !x.joint && !done(x) && arriving(x) > 0).sort((a, b) => a.target - a.saved - (b.target - b.saved))[0];
  if (!g || more < 10) return null;
  const monthly = arriving(g);
  const end = goalEnd({ ...g, monthly: monthly + more });
  return !end || end === goalEnd({ ...g, monthly }) ? null : { g, more, over, end };
}

export function Goals() {
  const { busy, run } = useBusy();
  const saved = () => state.goals.reduce((s, g) => s + g.saved, 0);
  const target = () => state.goals.reduce((s, g) => s + ownTarget(g), 0);
  const monthly = () => state.goals.filter((g) => !done(g)).reduce((s, g) => s + arriving(g), 0);
  const spare = () => [...new Set(state.goals.flatMap((g) => g.account ?? []))].map((id) => ({ id, rest: unplanned(id) })).filter((x) => x.rest > 0);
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
  const list = () => state.goals.filter((g) => canFeed(s, g));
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
type Step = "view" | "form" | "art" | "share" | "money" | "feed" | "feedsum" | { out: string };

function GoalSteps(props: { old?: Accessor<Goal>; feed?: string }) {
  const { old, feed } = untrack(() => ({ old: props.old, feed: props.feed }));
  const start = untrack(() => old?.());
  const isNew = untrack(() => onceReached(() => !!old && done(old())));
  const { busy, run } = useBusy();
  const streams = () => (old ? standing().filter((s) => canFeed(s, old())) : []);
  const [step, setStep] = createSignal<Step>(!start ? "form" : untrack(streams).some((s) => s.key === feed) ? "feedsum" : "view");
  const [key, setKey] = createSignal(feed);
  const [name, setName] = createSignal("");
  const [art, setArt] = createSignal<string>();
  const [target, setTarget] = createSignal("");
  const [monthly, setMonthly] = createSignal("");
  const usual: string | null = untrack(holders).find((a) => a.kind === "sparen" && everyday(a) !== undefined)?.id ?? untrack(holders)[0]?.id ?? null;
  const [account, setAccount] = createSignal<string | null>(usual);
  const [shared, setShared] = createSignal<string[]>([]);
  const owns = () => !old || isOwner(old());
  const isShareable = () => !old || (isOwner(old()) && (!!old().joint || state.accounts.some((a) => a.id === old().account && isMine(a))));
  const shown = () => art() ?? guess(name()) ?? "z-zielscheibe";
  const view = () => setStep("view");
  const typed = () => ({ name: name().trim(), art: shown(), account: account(), target: toNumber(target()), monthly: toNumber(monthly()) });
  let opened: ReturnType<typeof typed>;
  const edit = () => {
    const g = old!();
    setName(g.name);
    setArt(g.art);
    setTarget(asTyped(g.target));
    setMonthly(g.monthly ? asTyped(g.monthly) : "");
    setAccount(g.account ?? usual);
    opened = { ...typed(), account: g.account };
    setStep("form");
  };
  const fed = () => !!old && keepsFeeds(old(), account());
  const end = () => {
    const [goal, saved] = [typed(), old?.().saved ?? 0];
    return goal.target > saved ? goalEnd({ ...goal, saved, ...(fed() && { monthly: arriving(old!()) }) }) : null;
  };
  const places = () => holders(old?.().account);
  const AccountPick = () => <Show when={places().length > 1 || (old && !old().account && places().length)}><Select label="Konto" hideLabel width="fill" options={places().map((a) => ({ value: a.id, label: `Liegt auf ${a.name}`, glyph: () => <Glyph name="IconWallet" size={16} /> }))} value={account() ?? ""} onChange={setAccount} /></Show>;
  const feedOn = (feeds: Feed[], account = old!().account) => putGoal({ ...old!(), account, ...withFeeds(feeds) });
  const cheer = () => setTimeout(() => burst(document.querySelector(".sheet .portrait")), 80);

  const save = () => run(async () => {
    const now = old?.();
    const next = now ? onlyChanges(opened, typed(), now) : typed();
    const feeds = now && keepsFeeds(now, next.account) ? { monthly: now.monthly, feeds: now.feeds } : {};
    const goal = { ...next, saved: now?.saved ?? 0, ...feeds, id: start?.id ?? null, shared: start ? [] : shared() };
    if (!(await (goal.shared.length ? attempt(confirmed(() => act({ do: "putGoal", goal })).then((id) => id !== undefined)) : putGoal(goal)))) return;
    if (start) view(); else close();
    say(start ? `${next.name} ist gespeichert.` : `${next.name} ist angelegt.`);
  });
  const drop = () => run(async () => {
    const { name: gone, joint } = old!();
    if (await tell({ do: "deleteGoal", id: start!.id })) { close(); sayDone(`${gone} ist gelöscht. ${joint ? "Was die anderen beigetragen haben, behalten sie als eigenes Sparziel." : "Das Geld bleibt auf dem Konto."}`); }
  });
  const leave = () => run(async () => {
    const { saved } = old!();
    if (await tell({ do: "leaveGoal", id: start!.id })) { close(); say(saved ? `Du bist raus. Deine ${money(saved)} sind jetzt ein eigenes Sparziel.` : "Du bist raus."); }
  });
  const formBody = () => (
    <div class="stack">
      <Show when={owns()}>
        <SymbolButton art={shown()} onClick={() => setStep("art")} />
        <Field label="Name" hint="Name, etwa Urlaub am Meer" value={name()} onChange={setName} />
        <Field label={`${currencySign()} insgesamt`} hint={`So viel brauchst du, in ${currencySign()}`} value={target()} onChange={setTarget} clean={amountOnly} number />
      </Show>
      <Show when={fed()} fallback={<Field label={`${currencySign()} jeden Monat`} hint={`Jeden Monat, in ${currencySign()}`} value={monthly()} onChange={setMonthly} clean={amountOnly} number />}><p class="from center">{arriving(old!()) > 0 ? `Jeden Monat kommen ${euros(arriving(old!()))} aus deinen Buchungen dazu.` : "Aus deinen Buchungen kommt zurzeit nichts dazu."}</p></Show>
      <AccountPick />
      <Show when={isShareable()}><ShareRow value={old ? savers(old()) : shared()} sub={!(old ? savers(old()) : shared()).length && seeing(account()).length ? "Wer das Konto sieht" : undefined} onClick={() => setStep("share")} /></Show>
      <Show when={!old?.().joint && !shared().length && end()}>{(end) => <p class="note ok" role="status">Damit hast du es im {farMonth(end())} geschafft.</p>}</Show>
    </div>
  );

  function shareStep(): FrameParts {
    const toForm = () => setStep("form");
    const value = () => (old ? savers(old()) : shared());
    const turn = (person: string) => {
      if (!old) return setShared(turned(shared(), person));
      const part = old().joint?.people.find((p) => p.person === person);
      if (!part) return void addSaver(start!.id, person);
      if (part.saved) return setStep({ out: person });
      void dropSaver(start!.id, person);
    };
    return {
      title: "Freigeben", back: toForm, foot: <Action label="Zurück" glyph="IconBack" onClick={toForm} />,
      body: <div class="stack"><Seers value={value()} onTurn={turn} note="Alle zahlen eigenes Geld ein und sehen, wer wie viel beigetragen hat. Deine Konten und Buchungen sieht dadurch niemand." /></div>,
    };
  }
  function outStep(person: string): FrameParts {
    const saved = () => old!().joint?.people.find((p) => p.person === person)?.saved ?? 0;
    const back = () => setStep("share");
    const out = () => run(async () => {
      if (!(await dropSaver(start!.id, person))) return;
      back();
      say(`${nameFor(person)} ist nicht mehr dabei.`);
    });
    return {
      title: `${nameFor(person)} herausnehmen?`, at: "out", back,
      foot: <><Action label="Abbrechen" glyph="IconClose" onClick={back} /><Action label="Herausnehmen" ask="Wirklich herausnehmen?" glyph="IconSignOut" disabled={busy()} onClick={out} /></>,
      body: <p class="said">{nameFor(person)} hat schon {money(saved())} beigetragen. Diese Summe fehlt euch dann und wird für {nameFor(person)} ein eigenes Sparziel.</p>,
    };
  }

  function moneyStep(): FrameParts {
    const [way, setWay] = createSignal("in");
    const [sum, setSum] = createSignal("");
    const n = () => toNumber(sum());
    const lies = () => old!().account ?? account();
    const most = () => { const on = lies(); return way() === "out" ? old!().saved : on === null ? Infinity : Math.max(0, unplanned(on)); };
    const move = () => run(async () => {
      const [into, amount] = [way() === "in", n()];
      const pay = { do: "payIn", id: start!.id, amount: into ? amount : -amount };
      if (!(await tell(lies() === old!().account ? pay : { do: "all", commands: [{ do: "putGoal", goal: { ...old!(), account: lies() } }, pay] }))) return;
      view();
      if (into) cheer();
      sayDone(into ? `${money(amount)} gehören jetzt zu ${old!().name}.` : `${money(amount)} sind wieder frei.`);
    });
    return {
      back: view,
      foot: <><Action label="Zurück" glyph="IconBack" onClick={view} /><Action label={way() === "in" ? "Dazulegen" : "Herausnehmen"} glyph="IconCheck" main disabled={!(n() > 0) || n() > most() || busy()} onClick={move} /></>,
      body: (
        <div class="stack">
          <Seg label="Richtung" items={[["in", "Dazulegen"], ["out", "Herausnehmen"]]} value={way()} onChange={setWay} />
          <AmountInput label="Betrag" focus value={sum()} onChange={setSum} />
          <Show when={way() === "in" && !old!().account}><AccountPick /></Show>
          <Show when={most() !== Infinity}><p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{way() === "in" ? `Auf ${accountName(lies()!)} sind noch ${money(most())} frei` : `In diesem Ziel liegen ${old!().joint ? "von dir " : ""}${money(most())}`}</p></Show>
          <Show when={lies()}><p class="from center">Auf dem Konto selbst ändert sich nichts.</p></Show>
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
          <p class="said">{streams().length ? `Was davon soll jeden Monat zu ${old!().name} zählen?` : `${isLoose(old!()) ? "Auf deinen Konten" : `Auf ${accountName(old!().account!)}`} landet noch nichts, das sich jeden Monat wiederholt. Sobald ein Betrag dreimal gleich angekommen ist, kannst du ihn hier wählen.`}</p>
          <div class="rows"><For each={streams()}>{(s) => <Row name={s.name} sub={s.way} tile={<Tile art="z-abo" />} value={money(s.amount)} under={under(s)} onClick={() => { setKey(s.key); setStep("feedsum"); }} />}</For></div>
        </div>
      ),
    };
  }
  function feedSumStep(): FrameParts {
    const chosen = streams().find((s) => s.key === key())!;
    const before = old!().feeds?.find((f) => f.key === chosen.key)?.amount;
    const most = () => spareOf(chosen, start!.id);
    const [text, setText] = createSignal(asTyped(before ?? Math.min(most(), chosen.amount)));
    const n = () => toNumber(text());
    const back = () => setStep(feed ? "view" : "feed");
    const put = () => run(async () => {
      const amount = n();
      if (!(await feedOn([...(old!().feeds ?? []).filter((f) => f.key !== chosen.key), { key: chosen.key, amount }], chosen.lands))) return;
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
    const facts = (): [string, string][] => {
      const { joint, account } = g();
      const monthly = arriving(g());
      const end = joint ? joint.end : goalEnd({ ...g(), monthly });
      return [
        ["Fehlt noch", money(g().target - inside(g()))],
        [joint ? "Von dir jeden Monat" : "Jeden Monat", monthly ? money(monthly) : g().monthly ? "zurzeit nichts" : "nichts eingeplant"],
        ["Fertig", end ? farMonth(end) : monthly && !joint ? "in über 100 Jahren" : "offen"],
        ...(account ? [[joint ? "Dein Teil liegt auf" : "Liegt auf", accountName(account)] as [string, string]] : []),
      ];
    };
    const unlink = (key: string) => run(async () => {
      if (await feedOn(g().feeds!.filter((x) => x.key !== key))) sayDone("Die Buchung zählt nicht mehr zu diesem Ziel.");
    });
    return (
      <div class="stack">
        <Show when={done(g()) && ownFigure()} fallback={<Portrait art={g().art} name={g().name} />}>{(me) => <span class="portrait" aria-hidden="true"><Glad me={me()} art={g().art} leaps={isNew()} /></span>}</Show>
        <div class="head"><p class="big glim-num">{money(inside(g()))}</p><p class="quiet">von {euros(g().target)}</p></div>
        <Bar share={inside(g()) / g().target} />
        <Show when={done(g())}><p class="note ok">Geschafft! {g().joint ? <>Zusammen habt ihr das Geld für {g().name}.</> : <>Das Geld für {g().name} ist zusammen.</>}</p></Show>
        <Show when={g().joint}>
          {(joint) => (
            <div class="labelled">
              <span class="cap">Beigetragen</span>
              <div class="rows"><For each={joint().people}>{(p) => <Row name={nameFor(p.person)} sub={p.day ? `zuletzt am ${shortDay(p.day)}` : "noch nichts"} tile={<Face p={state.people.find((x) => x.id === p.person)} name={nameFor(p.person)} />} value={money(p.saved)} />}</For></div>
            </div>
          )}
        </Show>
        <Show when={!done(g())}><Facts list={facts()} /></Show>
        <div class="rows">
          <For each={g().feeds}>
            {(f) => {
              const s = () => streams().find((x) => x.key === f.key);
              const called = () => s()?.name ?? f.key.split("|")[0];
              const when = () => {
                const last = lastFor(f.key);
                return stillComes(f.key) ? `${money(f.amount)} jeden Monat${s()?.way ? `, ${s()!.way}` : ""}` : last ? `zuletzt am ${shortDay(last.day)} gekommen` : "kommt zurzeit nicht";
              };
              return <Row name={called()} sub={when()} tile={<Tile art="z-abo" />} end={<button type="button" class="icon" aria-label={`${called()} nicht mehr zuordnen`} title="Nicht mehr zuordnen" disabled={busy()} onClick={() => unlink(f.key)}><Glyph name="IconUnlink" size={18} /></button>} />;
            }}
          </For>
          <Show when={!done(g())}><Row class="at-feed" name="Wiederkehrende Buchung" sub="Zählt jeden Monat von selbst dazu" tile={<Tile art="z-abo" />} onClick={() => setStep("feed")} /></Show>
        </div>
      </div>
    );
  };
  const parts = steps(step, (at): FrameParts => {
    if (typeof at === "object") return outStep(at.out);
    switch (at) {
      case "art": return { title: "Bild wählen", back: () => setStep("form"), body: <ArtGrid value={shown()} onPick={(a) => { setArt(a); setStep("form"); }} hint="Zum Beispiel Urlaub oder Auto" /> };
      case "form": return { title: !owns() ? "Dein Teil" : start ? "Sparziel bearbeiten" : "Neues Sparziel", back: start && view, body: formBody(), foot: <><Show when={start}><Show when={owns()} fallback={<Action label="Aussteigen" ask="Wirklich aussteigen?" glyph="IconSignOut" class="away" disabled={busy()} onClick={leave} />}><Drop ask="Wirklich löschen?" disabled={busy()} onClick={drop} /></Show></Show>{saveFoot(start ? "Speichern" : "Anlegen", save, () => !name().trim() || !(typed().target > 0) || Number.isNaN(typed().monthly) || (!account() && !old?.().joint) || busy(), start ? "IconSave" : "IconCheck")}</> };
      case "share": return shareStep();
      case "money": return moneyStep();
      case "feed": return feedStep();
      case "feedsum": return feedSumStep();
      case "view": return { body: viewBody(), foot: <><Shut /><Action label="Bearbeiten" glyph="IconPencil" onClick={edit} /><Action label="Betrag ändern" glyph="IconCoins" main onClick={() => setStep("money")} /></> };
    }
  });
  return <SheetFrame steady title={parts().title ?? old!().name} at={parts().at ?? step() as string} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
