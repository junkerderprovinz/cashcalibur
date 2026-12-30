import { For, Show, createSignal, untrack } from "solid-js";
import { Card, EmptyState } from "@glimstone/solid";
import { CategoryPick } from "./categories.tsx";
import { Glyph } from "./glyph.tsx";
import { named, plural, t } from "./i18n.ts";
import { onlyChanges } from "./merge.ts";
import { act, state, type Place } from "./state.ts";
import { attempt, close, closeWithout, held, open, ruleHits, sayDone, tell, wordsOf } from "./store.ts";
import { bothNames } from "./stored-names.ts";
import { Action, CategoryTile, Drop, Row, SheetFrame, Switch, Tile, saveFoot } from "./ui.tsx";
import { Words, allWords } from "./words.tsx";

export function Rules() {
  const [find, setFind] = createSignal("");
  const q = () => find().trim().toLowerCase();
  const list = () => state.rules.filter((r) => [...wordsOf(r), ...bothNames(r.category), ...bothNames(r.sub)].join(" ").toLowerCase().includes(q()));
  const gather = () => state.projects.filter((p) => p.words?.length && `${p.words.join(" ")} ${p.name}`.toLowerCase().includes(q()));
  return (
    <div class="stack gap rules">
      <Card title={t("Rules")} hint={t("When the name of a new transaction has one of the keywords in it, the transaction gets this category by itself. You create a rule by choosing “All” when you categorise.")} hueIndex={0}>
        <Show when={state.rules.length} fallback={<EmptyState nested art="empty" title={t("No rules yet.")} />}>
          <div class="stack">
            <label class="field"><Glyph name="IconSearch" size={18} /><input type="search" aria-label={t("Search rules")} placeholder={t("Name or category")} value={find()} onInput={(e) => setFind(e.currentTarget.value)} /></label>
            <div class="rows"><For each={list()}>{(r) => <Row name={wordsOf(r).join(", ")} sub={r.sub && r.sub !== r.category ? `${named(r.sub)}, ${named(r.category)}` : named(r.category)} tile={<CategoryTile name={r.category} sub={r.sub} />} onClick={() => open({ kind: "rule", id: r.name })} />}</For></div>
            <Show when={!list().length}><p class="nothing">{t("No rule for “{text}”.", { text: find().trim() })}</p></Show>
          </div>
        </Show>
      </Card>
      <Show when={gather().length > 0}>
        <Card title={t("For collections")} hint={t("Matching transactions join the collection by themselves and keep their category.")} hueIndex={1}>
          <div class="rows"><For each={gather()}>{(p) => <Row name={p.words!.join(", ")} sub={p.name} tile={<Tile art={p.art} />} onClick={p.theirs ? undefined : () => open({ kind: "project", id: p.id })} />}</For></div>
        </Card>
      </Show>
      <Action label={t("New rule")} glyph="IconAdd" main wide onClick={() => open({ kind: "rule" })} />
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
    sayDone(n ? plural(n, "The rule is active and 1 transaction has a new category.", "The rule is active and {n} transactions have a new category.") : t("The rule applies from now on."));
  };
  const drop = async () => {
    setBusy(true);
    const gone = wordsOf(now()!);
    if (!(await tell({ do: "deleteRule", name: gone[0] }))) return void setBusy(false);
    close();
    sayDone(t("The rule for {words} has been deleted.", { words: gone.join(", ") }));
  };
  return (
    <SheetFrame steady title={old ? t("Edit rule") : t("New rule")} foot={<><Show when={old}><Drop ask={t("Really delete?")} disabled={busy()} onClick={drop} /></Show>{saveFoot(old ? t("Save") : t("Create"), save, () => !all().length || !place() || !!taken() || busy(), old ? "IconSave" : "IconCheck")}</>}>
      <div class="stack">
        <Words words={words()} text={text()} onWords={setWords} onText={setText} hint={t("Keyword, such as bakery")}>
          <Show when={taken()} fallback={<p class="from">{all().length > 1 ? `${t("One of them in the name is enough.")} ` : ""}{!all().length ? t("It is enough for the keyword to appear in the name. With four letters or fewer it has to stand there as a word of its own.") : hits() ? plural(hits(), "Fits 1 transaction.", "Fits {n} transactions.") : t("No transaction has a name like that so far.")}</p>}><p class="note warn" role="alert">{t("There is already a rule for “{word}”.", { word: taken()! })}</p></Show>
        </Words>
        <Show when={!choose() && place()} fallback={<CategoryPick income value={place()} onPick={(p) => { setPlace(p); setChoose(false); }} />}>
          {(p) => <Row name={named(p().sub ?? p().category)} sub={p().sub ? named(p().category) : t("Category")} tile={<CategoryTile name={p().category} sub={p().sub} />} onClick={() => setChoose(true)} />}
        </Show>
        <Show when={!choose()}><Switch label={t("For older transactions too")} art="sanduhr" checked={past()} onChange={setPast} /></Show>
      </div>
    </SheetFrame>
  );
}
