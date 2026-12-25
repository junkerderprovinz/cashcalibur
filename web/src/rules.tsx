import { For, Show, createSignal, untrack } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { CategoryPick, count } from "./categories.tsx";
import { Glyph } from "./glyph.tsx";
import { onlyChanges } from "./merge.ts";
import { act, state, type Place } from "./state.ts";
import { attempt, close, closeWithout, held, open, ruleHits, say, tell, wordsOf } from "./store.ts";
import { Action, CategoryTile, Row, SheetFrame, Switch, Tile, saveFoot } from "./ui.tsx";
import { Words, allWords } from "./words.tsx";

export function Rules() {
  const [find, setFind] = createSignal("");
  const q = () => find().trim().toLowerCase();
  const list = () => state.rules.filter((r) => `${wordsOf(r).join(" ")} ${r.category} ${r.sub ?? ""}`.toLowerCase().includes(q()));
  const gather = () => state.projects.filter((p) => p.words?.length && `${p.words.join(" ")} ${p.name}`.toLowerCase().includes(q()));
  return (
    <div class="stack gap rules">
      <Card title="Regeln" hint="Steckt eines der Stichwörter im Namen einer neuen Buchung, bekommt sie von selbst diese Kategorie. Eine Regel entsteht, sobald du beim Zuordnen „Alle“ wählst." hueIndex={0}>
        <Show when={state.rules.length} fallback={<EmptyState nested art="empty" title="Noch keine Regel da." />}>
          <div class="stack">
            <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label="Regeln durchsuchen" placeholder="Name oder Kategorie" value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
            <div class="rows"><For each={list()}>{(r) => <Row name={wordsOf(r).join(", ")} sub={r.sub && r.sub !== r.category ? `${r.sub}, ${r.category}` : r.category} tile={<CategoryTile name={r.category} sub={r.sub} />} onClick={() => open({ kind: "rule", id: r.name })} />}</For></div>
            <Show when={!list().length}><p class="nothing">Keine Regel zu „{find().trim()}“.</p></Show>
          </div>
        </Show>
      </Card>
      <Show when={gather().length > 0}>
        <Card title="Für Sammlungen" hint="Passende Buchungen kommen von selbst in die Sammlung, ihre Kategorie behalten sie." hueIndex={1}>
          <div class="rows"><For each={gather()}>{(p) => <Row name={p.words!.join(", ")} sub={p.name} tile={<Tile art={p.art} />} onClick={() => open({ kind: "project", id: p.id })} />}</For></div>
        </Card>
      </Show>
      <Action label="Neue Regel" glyph="IconAdd" main wide onClick={() => open({ kind: "rule" })} />
    </div>
  );
}

export function RuleWindow(props: { id?: string }) {
  const old = untrack(() => state.rules.find((r) => r.name === props.id));
  const now = held(() => state.rules, old?.name);
  const [words, setWords] = createSignal<string[]>(old ? wordsOf(old) : []);
  const [text, setText] = createSignal("");
  const [place, setPlace] = createSignal<Place | null>(old ? { category: old.category, sub: old.sub } : null);
  const [past, setPast] = createSignal(true);
  const [choose, setChoose] = createSignal(!old);
  const [busy, setBusy] = createSignal(false);
  closeWithout(() => !old || busy() || now());
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
  const all = () => allWords(words(), text());
  const hits = () => (all().length ? ruleHits(all(), old?.id).length : 0);
  // While it is being saved, the rule itself already holds the words.
  const taken = () => (busy() ? undefined : all().find((w) => state.rules.some((r) => r.id !== old?.id && wordsOf(r).some((x) => same(x, w)))));
  const typed = () => ({ words: all(), place: place() });
  const opened = untrack(typed);
  const save = async () => {
    setBusy(true);
    const was = now();
    const rule = was ? onlyChanges(opened, typed(), { words: wordsOf(was), place: { category: was.category, sub: was.sub } }) : typed();
    const n = await attempt(act<number>({ do: "putRule", ...rule, old: past(), was: was?.name ?? null }));
    if (n === undefined) return void setBusy(false);
    close();
    say(n ? `Die Regel gilt, ${count(n)} ${n === 1 ? "ist" : "sind"} neu zugeordnet.` : "Die Regel gilt ab jetzt.");
  };
  const drop = async () => {
    setBusy(true);
    const gone = wordsOf(now()!);
    if (!(await tell({ do: "deleteRule", name: gone[0] }))) return void setBusy(false);
    close();
    say(`Die Regel für ${gone.join(", ")} ist gelöscht.`);
  };
  return (
    <SheetFrame steady title={old ? "Regel bearbeiten" : "Neue Regel"} foot={saveFoot(old ? "Speichern" : "Anlegen", save, () => !all().length || !place() || !!taken() || busy(), old ? "IconSave" : "IconCheck")}>
      <div class="stack">
        <Words words={words()} text={text()} onWords={setWords} onText={setText} hint="Stichwort, etwa Bäckerei">
          <Show when={taken()} fallback={<p class="from">{all().length > 1 ? "Eines davon im Namen reicht. " : ""}{!all().length ? "Es reicht, wenn das Stichwort im Namen vorkommt. Mit höchstens vier Buchstaben muss es dort als eigenes Wort stehen." : hits() ? `Passt auf ${count(hits())}.` : "Bisher heißt keine Buchung so."}</p>}><p class="note warn" role="alert">Für „{taken()}“ gibt es schon eine Regel.</p></Show>
        </Words>
        <Show when={!choose() && place()} fallback={<CategoryPick income value={place()} onPick={(p) => { setPlace(p); setChoose(false); }} />}>
          {(p) => <Row name={p().sub ?? p().category} sub={p().sub ? p().category : "Kategorie"} tile={<CategoryTile name={p().category} sub={p().sub} />} onClick={() => setChoose(true)} />}
        </Show>
        <Show when={!choose()}><Switch label="Auch für alte Buchungen" art="sanduhr" checked={past()} onChange={setPast} /></Show>
        <Show when={old && !choose()}><Action label="Regel löschen" ask="Wirklich löschen?" glyph="IconTrash" wide disabled={busy()} onClick={drop} /></Show>
      </div>
    </SheetFrame>
  );
}
