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
import { named, t } from "./i18n.ts";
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

export const GoalRow = (props: { g: Goal }) => <ThingRow art={props.g.art} name={props.g.name} sub={goalLine(props.g)} value={euros(inside(props.g))} under={t("of {sum}", { sum: euros(props.g.target) })} share={inside(props.g) / props.g.target} onClick={() => open({ kind: "goal", id: props.g.id })} />;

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
    say(t("{sum} a month is now planned for {goal}.", { goal: g.name, sum: euros(g.monthly + more) }));
  });
  return (
    <Show when={state.goals.length} fallback={<div class="blank glim-hue"><Portrait art="z-zielscheibe" /><h2>{t("What are you saving for?")}</h2><p class="said">{t("Give your savings a goal. Then you can see how much is still missing and when you will get there.")}</p><Action label={t("Create your first savings goal")} glyph="IconAdd" main onClick={() => open({ kind: "goal" })} /></div>}>
      <div class="grid two">
        <div class="stack">
          <Hero label={t("Set aside for your goals")} value={saved()} format={money}>
            <span class="hero-line">{monthly() > 0 ? t("of {target}, with {sum} added every month", { target: euros(target()), sum: euros(monthly()) }) : t("of {sum}", { sum: euros(target()) })}</span>
            <Bar share={saved() / target()} />
          </Hero>
          <For each={spare()}>{(x) => <p class="from center">{t("There is still {sum} without a goal in {account}.", { account: accountName(x.id), sum: euros(x.rest) })}</p>}</For>
        </div>
        <div class="stack gap">
          <Card title={t("Your savings goals")} hint={t("Your money stays in the account. The app only remembers how much of it is meant for what.")} hueIndex={3}>
            <div class="rows"><For each={state.goals}>{(g) => <GoalRow g={g} />}</For></div>
          </Card>
          <Show when={savingIdea()}>
            {(idea) => (
              <Card title={t("A suggestion from your AI")} hueIndex={4}>
                <p class="said">{t("In a normal month you have about {over} left. With {more} more, you would reach {goal} as early as {month}.", { over: euros(idea().over), more: euros(idea().more), goal: idea().g.name, month: farMonth(idea().end) })}</p>
                <div class="acts">
                  <Action label={t("No thanks")} glyph="IconClose" onClick={closeIdea} />
                  <Action label={t("Apply")} glyph="IconCheck" main disabled={busy()} onClick={() => follow(idea())} />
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
  const line = (g: Goal) => { const f = g.feeds?.find((x) => x.key === s.key); return f ? t("gets {sum} a month", { sum: euros(f.amount) }) : goalLine(g); };
  return {
    at: "goal", back: done, foot: <Action label={t("Back")} glyph="IconBack" onClick={done} />,
    body: (
      <div class="stack">
        <p class="said">{list().length ? t("Which savings goal should {name} count towards every month?", { name: s.name }) : t("There is no savings goal in {account} yet.", { account: accountName(s.lands) })}</p>
        <div class="rows"><For each={list()}>{(g) => <Row class="thing" name={g.name} sub={line(g)} tile={<span class="tile art" aria-hidden="true"><Picture art={g.art} /></span>} onClick={() => open({ kind: "goal", id: g.id, feed: s.key })} />}</For></div>
        <Show when={!list().length}><Action label={t("Create a savings goal")} glyph="IconAdd" wide onClick={() => open({ kind: "goal" })} /></Show>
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
  const AccountPick = () => <Show when={places().length > 1 || (old && !old().account && places().length)}><Select label={t("Account")} hideLabel width="fill" options={places().map((a) => ({ value: a.id, label: t("Kept in {account}", { account: named(a.name) }), glyph: () => <Glyph name="IconWallet" size={16} /> }))} value={account() ?? ""} onChange={setAccount} /></Show>;
  const feedOn = (feeds: Feed[], account = old!().account) => putGoal({ ...old!(), account, ...withFeeds(feeds) });
  const cheer = () => setTimeout(() => burst(document.querySelector(".sheet .portrait")), 80);

  const save = () => run(async () => {
    const now = old?.();
    const next = now ? onlyChanges(opened, typed(), now) : typed();
    const feeds = now && keepsFeeds(now, next.account) ? { monthly: now.monthly, feeds: now.feeds } : {};
    const goal = { ...next, saved: now?.saved ?? 0, ...feeds, id: start?.id ?? null, shared: start ? [] : shared() };
    if (!(await (goal.shared.length ? attempt(confirmed(() => act({ do: "putGoal", goal })).then((id) => id !== undefined)) : putGoal(goal)))) return;
    if (start) view(); else close();
    say(t(start ? "{name} is saved." : "{name} is set up.", { name: next.name }));
  });
  const drop = () => run(async () => {
    const { name: gone, joint } = old!();
    if (await tell({ do: "deleteGoal", id: start!.id })) { close(); sayDone(t(joint ? "{name} is deleted. The others keep what they have put in as a savings goal of their own." : "{name} is deleted. The money stays in the account.", { name: gone })); }
  });
  const leave = () => run(async () => {
    const { saved } = old!();
    if (await tell({ do: "leaveGoal", id: start!.id })) { close(); say(saved ? t("You're out. Your {sum} is now a savings goal of its own.", { sum: money(saved) }) : t("You're out.")); }
  });
  const formBody = () => (
    <div class="stack">
      <Show when={owns()}>
        <SymbolButton art={shown()} onClick={() => setStep("art")} />
        <Field label={t("Name")} hint={t("Name, such as Seaside holiday")} value={name()} onChange={setName} />
        <Field label={t("{sign} in total", { sign: currencySign() })} hint={t("How much you need, in {sign}", { sign: currencySign() })} value={target()} onChange={setTarget} clean={amountOnly} number />
      </Show>
      <Show when={fed()} fallback={<Field label={t("{sign} every month", { sign: currencySign() })} hint={t("Every month, in {sign}", { sign: currencySign() })} value={monthly()} onChange={setMonthly} clean={amountOnly} number />}><p class="from center">{arriving(old!()) > 0 ? t("{sum} is added from your transactions every month.", { sum: euros(arriving(old!())) }) : t("Nothing is being added from your transactions at the moment.")}</p></Show>
      <AccountPick />
      <Show when={isShareable()}><ShareRow value={old ? savers(old()) : shared()} sub={!(old ? savers(old()) : shared()).length && seeing(account()).length ? t("Whoever can see the account") : undefined} onClick={() => setStep("share")} /></Show>
      <Show when={!old?.().joint && !shared().length && end()}>{(end) => <p class="note ok" role="status">{t("That gets you there in {month}.", { month: farMonth(end()) })}</p>}</Show>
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
      title: t("Share|a savings goal"), back: toForm, foot: <Action label={t("Back")} glyph="IconBack" onClick={toForm} />,
      hint: t("Everyone puts in their own money and sees who has put in how much. This doesn't show anyone your accounts or transactions."),
      body: <div class="stack"><Seers value={value()} onTurn={turn} /></div>,
    };
  }
  function outStep(person: string): FrameParts {
    const saved = () => old!().joint?.people.find((p) => p.person === person)?.saved ?? 0;
    const back = () => setStep("share");
    const out = () => run(async () => {
      if (!(await dropSaver(start!.id, person))) return;
      back();
      say(t("{name} is no longer part of it.", { name: nameFor(person) }));
    });
    return {
      title: t("Take {name} out?", { name: nameFor(person) }), at: "out", back,
      foot: <><Action label={t("Cancel")} glyph="IconClose" onClick={back} /><Action label={t("Take out")} ask={t("Really take out?")} glyph="IconSignOut" disabled={busy()} onClick={out} /></>,
      body: <p class="said">{t("{name} has already put in {sum}. That amount then leaves this goal and becomes a savings goal of its own for {name}.", { name: nameFor(person), sum: money(saved()) })}</p>,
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
      sayDone(t(into ? "{sum} now belongs to {goal}." : "{sum} is free again.", { sum: money(amount), goal: old!().name }));
    });
    return {
      back: view,
      hint: lies() ? t("Nothing changes in the account itself.") : undefined,
      foot: <><Action label={t("Back")} glyph="IconBack" onClick={view} /><Action label={way() === "in" ? t("Put in") : t("Take out")} glyph="IconCheck" main disabled={!(n() > 0) || n() > most() || busy()} onClick={move} /></>,
      body: (
        <div class="stack">
          <Seg label={t("Direction")} items={[["in", t("Put in")], ["out", t("Take out")]]} value={way()} onChange={setWay} />
          <AmountInput label={t("Amount")} focus value={sum()} onChange={setSum} />
          <Show when={way() === "in" && !old!().account}><AccountPick /></Show>
          <Show when={most() !== Infinity}><p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{way() === "in" ? t("{sum} is still free in {account}", { account: accountName(lies()!), sum: money(most()) }) : t(old!().joint ? "You have {sum} in this goal" : "There is {sum} in this goal", { sum: money(most()) })}</p></Show>
        </div>
      ),
    };
  }
  function feedStep(): FrameParts {
    const under = (s: Standing) => (old!().feeds?.some((f) => f.key === s.key) ? t("already counts") : t("{sum} still free", { sum: euros(spareOf(s)) }));
    return {
      title: t("Recurring transaction"), back: view, foot: <Action label={t("Back")} glyph="IconBack" onClick={view} />,
      body: (
        <div class="stack">
          <p class="said">{streams().length ? t("Which of these should count towards {goal} every month?", { goal: old!().name }) : isLoose(old!()) ? t("Nothing that repeats every month arrives in your accounts yet. Once the same amount has come in three times, you can choose it here.") : t("Nothing that repeats every month arrives in {account} yet. Once the same amount has come in three times, you can choose it here.", { account: accountName(old!().account!) })}</p>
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
      say(t("{sum} of it now counts towards {goal} every month.", { sum: money(amount), goal: old!().name }));
    });
    return {
      back, foot: <><Action label={t("Back")} glyph="IconBack" onClick={back} /><Action label={t("Assign")} glyph="IconCheck" main disabled={!(n() > 0) || n() > most() || busy()} onClick={put} /></>,
      body: (
        <div class="stack">
          <Row name={chosen.name} sub={chosen.way} tile={<Tile art="z-abo" />} value={money(chosen.amount)} under={t("every month")} />
          <AmountInput label={t("Amount for this goal")} focus value={text()} onChange={setText} />
          <p class={n() > most() ? "note warn" : "quiet center"} role={n() > most() ? "alert" : undefined}>{most() < chosen.amount ? t("{sum} of it is still free", { sum: money(most()) }) : t("This much of it counts towards this goal")}</p>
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
        [t("Still missing"), money(g().target - inside(g()))],
        [joint ? t("From you every month") : t("Every month"), monthly ? money(monthly) : g().monthly ? t("nothing at the moment") : t("nothing planned")],
        [t("Done"), end ? farMonth(end) : monthly && !joint ? t("in over 100 years") : t("open")],
        ...(account ? [[joint ? t("Your part is kept in") : t("Kept in"), accountName(account)] as [string, string]] : []),
      ];
    };
    const unlink = (key: string) => run(async () => {
      if (await feedOn(g().feeds!.filter((x) => x.key !== key))) sayDone(t("The transaction no longer counts towards this goal."));
    });
    return (
      <div class="stack">
        <Show when={done(g()) && ownFigure()} fallback={<Portrait art={g().art} name={g().name} />}>{(me) => <span class="portrait" aria-hidden="true"><Glad me={me()} art={g().art} leaps={isNew()} /></span>}</Show>
        <div class="head"><p class="big glim-num">{money(inside(g()))}</p><p class="quiet">{t("of {sum}", { sum: euros(g().target) })}</p></div>
        <Bar share={inside(g()) / g().target} />
        <Show when={done(g())}><p class="note ok">{t(g().joint ? "You did it! Together you have the money for {goal}." : "You did it! You have the money for {goal}.", { goal: g().name })}</p></Show>
        <Show when={g().joint}>
          {(joint) => (
            <div class="labelled">
              <span class="cap">{t("Put in so far")}</span>
              <div class="rows"><For each={joint().people}>{(p) => <Row name={nameFor(p.person)} sub={p.day ? t("last on {day}", { day: shortDay(p.day) }) : t("nothing yet")} tile={<Face p={state.people.find((x) => x.id === p.person)} name={nameFor(p.person)} />} value={money(p.saved)} />}</For></div>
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
                return stillComes(f.key) ? `${t("{sum} every month", { sum: money(f.amount) })}${s()?.way ? `, ${s()!.way}` : ""}` : last ? t("last came in on {day}", { day: shortDay(last.day) }) : t("not coming in at the moment");
              };
              return <Row name={called()} sub={when()} tile={<Tile art="z-abo" />} end={<button type="button" class="icon" aria-label={t("Stop counting {name}", { name: called() })} title={t("Stop counting this")} disabled={busy()} onClick={() => unlink(f.key)}><Glyph name="IconUnlink" size={18} /></button>} />;
            }}
          </For>
          <Show when={!done(g())}><Row class="at-feed" name={t("Recurring transaction")} sub={t("Adds to it every month by itself")} tile={<Tile art="z-abo" />} onClick={() => setStep("feed")} /></Show>
        </div>
      </div>
    );
  };
  const parts = steps(step, (at): FrameParts => {
    if (typeof at === "object") return outStep(at.out);
    switch (at) {
      case "art": return { title: t("Choose a picture"), back: () => setStep("form"), body: <ArtGrid value={shown()} onPick={(a) => { setArt(a); setStep("form"); }} hint={t("For example holiday or car")} /> };
      case "form": return { title: !owns() ? t("Your part") : start ? t("Edit savings goal") : t("New savings goal"), back: start && view, body: formBody(), foot: <><Show when={start}><Show when={owns()} fallback={<Action label={t("Leave")} ask={t("Really leave?")} glyph="IconSignOut" class="away" disabled={busy()} onClick={leave} />}><Drop ask={t("Really delete?")} disabled={busy()} onClick={drop} /></Show></Show>{saveFoot(start ? t("Save") : t("Create"), save, () => !name().trim() || !(typed().target > 0) || Number.isNaN(typed().monthly) || (!account() && !old?.().joint) || busy(), start ? "IconSave" : "IconCheck")}</> };
      case "share": return shareStep();
      case "money": return moneyStep();
      case "feed": return feedStep();
      case "feedsum": return feedSumStep();
      case "view": return { body: viewBody(), foot: <><Shut /><Action label={t("Edit")} glyph="IconPencil" onClick={edit} /><Action label={t("Change amount")} glyph="IconCoins" main onClick={() => setStep("money")} /></> };
    }
  });
  return <SheetFrame steady title={parts().title ?? old!().name} hint={parts().hint} at={parts().at ?? step() as string} back={parts().back} foot={parts().foot}>{parts().body}</SheetFrame>;
}
