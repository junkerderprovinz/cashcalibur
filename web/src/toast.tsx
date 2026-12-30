import { Show, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";
import { state } from "./state.ts";
import { holdToast, linger, takeBack, unsay } from "./store.ts";

const types = (at: EventTarget | null) => at instanceof HTMLElement && at.matches("input, textarea, [contenteditable]");

/** The short word on what has just happened, with a button where it can be taken back. */
export function Toast(props: { width: string; up: boolean }) {
  onMount(() => {
    const key = (e: KeyboardEvent) => {
      if (!state.undo || e.key.toLowerCase() !== "z" || !(e.ctrlKey || e.metaKey) || e.shiftKey || types(e.target)) return;
      e.preventDefault();
      void takeBack();
    };
    addEventListener("keydown", key);
    onCleanup(() => removeEventListener("keydown", key));
  });
  let before: EventTarget | null = null;
  /** The buttons go away with the toast, and the focus returns to where it was. */
  const press = (run: () => void) => {
    const to = before;
    run();
    if (to instanceof HTMLElement && to.isConnected) to.focus({ preventScroll: true });
  };
  return (
    <Portal>
      <div class="toast" classList={{ up: props.up, over: !!state.sheet }} data-w={props.width} role="status">
        <Show when={state.toast}>
          <div classList={{ asks: !!state.undo }} onPointerEnter={holdToast} onPointerLeave={linger} onFocusIn={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) before = e.relatedTarget; holdToast(); }} onFocusOut={linger}>
            <span>{state.toast}</span>
            <Show when={state.undo}>
              <button type="button" class="undo" aria-keyshortcuts="Control+Z Meta+Z" onClick={() => press(() => void takeBack())}>{t("Undo")}</button>
              <button type="button" class="icon" aria-label={t("Close the message")} title={t("Close")} onClick={() => press(unsay)}><Glyph name="IconClose" size={16} /></button>
            </Show>
          </div>
        </Show>
      </div>
    </Portal>
  );
}
