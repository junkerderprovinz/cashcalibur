import type { ConnectionTest } from "@glimstone/core";
import { createEffect, createSignal, onCleanup } from "solid-js";

export const SURE = "Wirklich trennen? Dann tipp noch einmal auf den Papierkorb.";
export const STATES = { ok: "Verbunden", unchecked: "Nicht geprüft", warn: "Läuft bald ab", fail: "Getrennt" };
export const buttons = (sure: boolean) => ({ test: "Testen", edit: "Bearbeiten", remove: sure ? "Wirklich trennen?" : "Trennen" });

/** Asks in the button itself: the second press removes. */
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
