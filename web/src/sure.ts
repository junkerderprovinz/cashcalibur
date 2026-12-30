import type { ConfirmAsk, ConnectionTest } from "@glimstone/core";
import { createEffect, createSignal, onCleanup } from "solid-js";
import { COMPONENTS, t } from "./i18n.ts";

export const STATES = { ok: t("Connected"), unchecked: t("Not checked"), warn: t("Expires soon"), fail: t("Disconnected") };
export const BUTTONS = { test: t("Test"), edit: t("Edit"), remove: t("Disconnect") };
export const REMOVE_ASK: ConfirmAsk = { question: t("Really disconnect?"), text: COMPONENTS.confirmButton };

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
    setTest((await work()) ? { tone: "ok", title: good } : { tone: "danger", title: t("Didn't work") });
  };
  return { test, run };
}
