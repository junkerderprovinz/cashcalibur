import { Show, createMemo, createSignal } from "solid-js";
import type { Person } from "./data.ts";
import { portraitOf } from "./persons.ts";

/** Pictures that were there before, so that a row drawn anew does not begin with the initial again. */
const seen = new Set<string>();
/** A person wherever one is shown. The initial stands in while there is no picture, or none that loads. */
export function Face(props: { p?: Person; name: string }) {
  const src = createMemo(() => props.p && portraitOf(props.p));
  const [loaded, setLoaded] = createSignal<string>();
  const ready = () => { const at = src(); return !!at && (at === loaded() || seen.has(at)); };
  return (
    <span class={!ready() ? "tile" : props.p!.figure ? "tile art" : "tile photo"} aria-hidden="true">
      <Show when={src()}>{(at) => <img src={at()} alt="" draggable={false} hidden={!ready()} onLoad={() => { seen.add(at()); setLoaded(at()); }} />}</Show>
      <Show when={!ready()}>{props.name.charAt(0).toUpperCase()}</Show>
    </span>
  );
}
