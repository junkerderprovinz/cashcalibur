import { createSignal, onCleanup, type Accessor } from "solid-js";

const PAUSE = 600;
/** A field that saves itself: it shows what is typed at once and sends it after a pause, when it is left, or when its window closes. `save` resolves to true once it is kept, until then the field holds on to the text. */
export function useAutosave(saved: Accessor<string>, save: (text: string) => Promise<unknown>) {
  const [typed, setTyped] = createSignal<string | null>(null);
  let waiting: string | null = null;
  let timer = 0;
  const flush = async () => {
    clearTimeout(timer);
    if (waiting === null) return;
    const text = waiting;
    waiting = null;
    const done = await save(text);
    if (waiting !== null) return;
    if (done) setTyped(null);
    else waiting = text;
  };
  const type = (text: string) => {
    setTyped(text);
    waiting = text;
    clearTimeout(timer);
    timer = window.setTimeout(flush, PAUSE);
  };
  onCleanup(flush);
  return { text: () => typed() ?? saved(), type, flush };
}
export type Autosave = ReturnType<typeof useAutosave>;
