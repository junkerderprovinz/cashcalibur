import { componentText, type ConfirmAsk, type ConnectionTest } from "@glimstone/core";
import { createEffect, createSignal, onCleanup } from "solid-js";

export const STATES = { ok: "Verbunden", unchecked: "Nicht geprüft", warn: "Läuft bald ab", fail: "Getrennt" };
export const BUTTONS = { test: "Testen", edit: "Bearbeiten", remove: "Trennen" };
export const REMOVE_ASK: ConfirmAsk = { question: "Wirklich trennen?", text: componentText("de").confirmButton };

/** Asks in the row itself: the second press goes ahead. */
export function useSure(run: () => void) {
  const [sure, setSure] = createSignal(false);
  createEffect(() => {
    if (!sure()) return;
    const t = setTimeout(() => setSure(false), 4000);
    onCleanup(() => clearTimeout(t));
  });
  return { sure, press: () => (sure() ? run() : setSure(true)) };
}
/** What a button shows of its last run. `good` is what it says when that went well. */
export function useTest(good: string) {
  const [test, setTest] = createSignal<ConnectionTest>();
  const run = async (work: () => Promise<unknown>) => {
    setTest({ busy: true });
    setTest((await work()) ? { tone: "ok", title: good } : { tone: "danger", title: "Hat nicht geklappt" });
  };
  return { test, run };
}
