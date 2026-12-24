import { onCleanup, onMount } from "solid-js";

/** Lets a mouse pull a strip or a wheel the way a finger does. A pull does not count as a click. */
export function drag(box: () => HTMLElement, axis: "x" | "y") {
  onMount(() => {
    const el = box();
    const side = axis === "x" ? "scrollLeft" : "scrollTop";
    let from = 0;
    let start = 0;
    let held = false;
    let moved = false;
    const at = (e: PointerEvent) => (axis === "x" ? e.clientX : e.clientY);
    const down = (e: PointerEvent) => { if (e.pointerType !== "mouse" || e.button || (e.target as Element).closest("[role=slider]")) return; held = true; moved = false; from = at(e); start = el[side]; };
    const move = (e: PointerEvent) => {
      if (!held || (!moved && Math.abs(at(e) - from) < 5)) return;
      moved = true;
      el.style.scrollSnapType = "none";
      el[side] = start - (at(e) - from);
    };
    const up = () => { if (!held) return; held = false; el.style.scrollSnapType = ""; if (moved) el.dispatchEvent(new Event("scroll")); };
    const click = (e: MouseEvent) => { if (moved) { e.stopPropagation(); e.preventDefault(); moved = false; } };
    const list: [EventTarget, string, EventListener, boolean][] = [[el, "pointerdown", down as EventListener, false], [window, "pointermove", move as EventListener, false], [window, "pointerup", up, false], [el, "click", click as EventListener, true]];
    list.forEach(([t, n, f, c]) => t.addEventListener(n, f, c));
    onCleanup(() => list.forEach(([t, n, f, c]) => t.removeEventListener(n, f, c)));
  });
}
