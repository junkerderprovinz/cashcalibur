import { For, Show, createEffect, createSignal, onCleanup, type JSX } from "solid-js";
import { thisMonth } from "./calendar.ts";
import { monthName, signed } from "./format.ts";
import { Glyph } from "./glyph.tsx";
import { finds, headline, questions, review, told, type Answer, type AnswerRow, type Entry, type Find, type Said } from "./ki.ts";
import { lastOf, monthRange, ownRange } from "./periods.ts";
import { sentence } from "./refusals.ts";
import { act, set, state } from "./state.ts";
import { attempt, close, open, setRange } from "./store.ts";
import { Action, CategoryTile, Row, SheetFrame, Tile, Typing, go } from "./ui.tsx";
import { Hearing, hears, useVoice } from "./voice.tsx";
import { ask, fromCents, type Refused } from "./wire.ts";

export { finds, headline };
export type { Answer, Find };

const hear = (path: string, body: object) => ask<Said>("POST", `ki/${path}`, body).then((said) => told(fromCents(said)));

/** What was said so far goes along, so a question can refer to it. What went wrong is an answer too, so nobody waits for one. */
async function send(question: string) {
  const { chat } = state;
  const before = chat.flatMap((c) => (c.a && !c.a.entry ? [{ question: c.q, text: c.a.text }] : [])).slice(-4);
  const mine = { who: "me" as const, q: question };
  set({ chat: [...chat, mine] });
  const a = await hear("ask", { question, before }).catch((e: Refused): Answer => ({ text: sentence(e.code), from: "Dazu habe ich nichts gerechnet" }));
  // Whoever has signed out meanwhile leaves no answer behind for the next person.
  if (state.chat.includes(mine)) set({ chat: [...state.chat, { who: "ki", q: question, a }] });
}

export function Ask() {
  let end!: HTMLDivElement;
  const [text, setText] = createSignal("");
  const busy = () => state.chat.at(-1)?.who === "me";
  createEffect(() => { if (state.ki.on && state.chat.length) end.scrollIntoView({ block: "end" }); });
  const say = (typed: string) => {
    const question = typed.trim();
    if (!question || busy()) return;
    setText("");
    void send(question);
  };
  const voice = useVoice(say);
  const ideas = () => questions().filter((q) => !state.chat.some((c) => c.who === "me" && c.q === q) && (state.ki.entry || !q.startsWith("Trag")));
  return (
    <Show when={state.ki.on} fallback={<div class="blank glim-hue"><Tile glyph="IconKi" /><h2>Hier kannst du deine Finanzen etwas fragen</h2><Action label="KI einrichten" glyph="IconKi" main onClick={() => go("einstellungen/ki")} /></div>}>
      <div class="chat glim-hue">
        <div class="talk" aria-live="polite">
          <Show when={!state.chat.length}><div class="blank small"><Tile glyph="IconKi" /><h2>Was möchtest du wissen?</h2></div></Show>
          <For each={state.chat}>{(c) => <Show when={c.a} fallback={<p class="mine">{c.q}</p>}>{(a) => <Reply a={a()} done={c.done} onDone={(done) => set({ chat: state.chat.map((x) => (x === c ? { ...x, done } : x)) })} />}</Show>}</For>
          <Show when={busy()}><div class="reply"><Typing /></div></Show>
          <div ref={end} />
        </div>
        <div class="asking">
          <Show when={ideas().length > 0}><div class="ideas"><For each={ideas()}>{(q) => <button type="button" class="chip" onClick={() => say(q)}>{q}</button>}</For></div></Show>
          <form class="search" onSubmit={(e) => { e.preventDefault(); say(text()); }}>
            <Show when={voice.heard() !== null} fallback={<label class="field"><input aria-label="Deine Frage" autocomplete="off" placeholder="Frag etwas zu deinem Geld" value={text()} onInput={(e) => setText(e.currentTarget.value)} /><Show when={hears}><button type="button" class="icon at-voice" aria-label="Sprechen" title="Sprechen" disabled={busy()} onClick={voice.start}><Glyph name="IconMic" size={20} /></button></Show></label>}><Hearing heard={voice.heard()!} onStop={voice.stop} /></Show>
            <button type="submit" class="icon main" aria-label="Fragen" title="Fragen" disabled={!text().trim() || busy()}><Glyph name="IconSend" size={18} /></button>
          </form>
        </div>
      </div>
    </Show>
  );
}

function Reply(props: { a: Answer; done?: string; onDone: (id: string) => void }) {
  const [busy, setBusy] = createSignal(false);
  const enter = async (e: Entry) => {
    setBusy(true);
    const id = await attempt(act<string>({ do: "addBooking", ...e }));
    if (id) props.onDone(id);
    else setBusy(false);
  };
  return (
    <div class="reply">
      <AnswerBody a={props.a} extra={(
        <Show when={props.a.entry}>
          {(e) => (
            <>
              <div class="rows"><Show when={props.done} keyed fallback={<EntryRow e={e()} />}>{(id) => <EntryRow e={e()} onClick={() => open({ kind: "booking", id })} />}</Show></div>
              <Show when={props.done} fallback={<div class="acts"><Action label="Eintragen" glyph="IconCheck" main disabled={busy()} onClick={() => enter(e())} /></div>}><p class="note ok" role="status">Ist eingetragen.</p></Show>
            </>
          )}
        </Show>
      )} />
    </div>
  );
}
const EntryRow = (props: { e: Entry; onClick?: () => void }) => <Row name={props.e.name} sub={props.e.sub ?? props.e.category ?? "Ohne Kategorie"} tile={<CategoryTile name={props.e.category} sub={props.e.sub} />} value={signed(props.e.amount)} onClick={props.onClick} />;

/** What was said, the figures it rests on and where they come from. A category leads to its page in the time it is about. */
export function AnswerBody(props: { a: Answer; month?: string; extra?: JSX.Element }) {
  const lead = (r: AnswerRow) => () => {
    close();
    setRange(r.since ? ownRange(`${r.since}-01`, lastOf(thisMonth())) : monthRange(r.month ?? props.month ?? thisMonth()));
    go(`auswertung/${encodeURIComponent(r.category!)}`);
  };
  return (
    <>
      <p class="said">{props.a.text}</p>
      <Show when={props.a.rows?.length}><div class="rows"><For each={props.a.rows}>{(r) => <Row name={r.name} value={r.value} tile={r.category ? <CategoryTile name={r.category} /> : undefined} onClick={r.category ? lead(r) : undefined} />}</For></div></Show>
      <p class="from">{props.a.from}</p>
      {props.extra}
    </>
  );
}

export function KiMonth(props: { month: string }) {
  const [a, setA] = createSignal<Answer>();
  let here = true;
  onCleanup(() => { here = false; });
  void hear("review", { month: props.month }).catch(() => review(props.month)).then((said) => { if (here) setA(said); });
  return (
    <SheetFrame title={`Dein ${monthName(props.month)}`} foot={<><Action label="Schließen" glyph="IconClose" onClick={close} /><Show when={state.ki.ask}><Action label="Etwas fragen" glyph="IconKi" main onClick={() => { close(); go("fragen"); }} /></Show></>}>
      <Show when={a()} fallback={<Typing />}>{(a) => <AnswerBody a={a()} month={props.month} />}</Show>
    </SheetFrame>
  );
}
