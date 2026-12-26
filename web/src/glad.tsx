import { createSignal, onCleanup, untrack } from "solid-js";
import type { Art, Person } from "./data.ts";
import { portraitOf } from "./persons.ts";
import { Picture } from "./ui.tsx";

/** The user's own figure, happy about what stands beside it. It begins with the face from the profile and keeps that one if the happy one cannot be drawn. */
export function Glad(props: { me: Person; art: Art; leaps: boolean }) {
  const { me, leaps } = untrack(() => ({ me: props.me, leaps: props.leaps }));
  const [src, setSrc] = createSignal(portraitOf(me)!);
  const [leaping, setLeaping] = createSignal(false);
  let here = true;
  onCleanup(() => { here = false; });
  void import("./happy.ts").then((m) => m.happyPicture(me.figure!)).catch(() => undefined).then((happy) => {
    if (!here) return;
    if (happy) setSrc(happy);
    setLeaping(leaps);
  });
  return <span class="glad"><img src={src()} alt="" draggable={false} data-leap={leaping() ? "" : undefined} /><Picture art={props.art} /></span>;
}
