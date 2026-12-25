import { createMemo, createSignal, type Accessor } from "solid-js";

/** What the pane beside a list shows: what was picked, before that the first one. It stays there while others come in or change their places. */
export function usePane<T extends { id?: string }>(list: Accessor<T[]>) {
  const [picked, pick] = createSignal<string>();
  const find = (id: string | undefined) => (id === undefined ? undefined : list().find((x) => x.id === id));
  const current = createMemo<T | undefined>((before) => find(picked()) ?? find(before?.id) ?? list()[0]);
  return { current, pick };
}
