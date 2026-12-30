import { For, Show, type JSX } from "solid-js";
import { Field } from "./fields.tsx";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();
/** The words of a rule with what is still in the field, each of them once. */
export const allWords = (words: string[], text: string) => [...words, ...text.split(",").map((w) => w.trim()).filter(Boolean)].filter((w, i, list) => list.findIndex((x) => same(x, w)) === i);

export function Words(props: { words: string[]; text: string; onWords: (words: string[]) => void; onText: (text: string) => void; hint: string; children: JSX.Element }) {
  return (
    <div class="labelled words">
      <Show when={props.words.length > 0}>
        <div class="chips"><For each={props.words}>{(w) => <button type="button" class="chip" aria-label={t("Remove the keyword {word}", { word: w })} onClick={() => props.onWords(props.words.filter((x) => x !== w))}>{w}<Glyph name="IconClose" size={12} /></button>}</For></div>
      </Show>
      <form class="search" onSubmit={(e) => { e.preventDefault(); props.onWords(allWords(props.words, props.text)); props.onText(""); }}>
        <Field label={t("Keyword")} hint={props.words.length ? t("Another keyword") : props.hint} value={props.text} onChange={(v) => props.onText(v)} />
        <button type="submit" class="icon boxed" aria-label={t("Add a keyword")} title={t("Add")} disabled={!props.text.trim()}><Glyph name="IconAdd" size={18} /></button>
      </form>
      {props.children}
    </div>
  );
}
