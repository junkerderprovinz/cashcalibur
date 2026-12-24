import { createMemo, createRoot } from "solid-js";
import { state } from "./state.ts";

export const today = () => state.today;
export const thisMonth = () => today().slice(0, 7);

const { recorded, complete } = createRoot(() => {
  const first = createMemo(() => state.bookings.at(-1)?.day ?? today());
  const recorded = createMemo(() => {
    const list: string[] = [];
    let [y, m] = first().split("-").map(Number);
    for (let at = first().slice(0, 7); at <= thisMonth(); at = `${y}-${String(m).padStart(2, "0")}`) {
      list.push(at);
      if (++m > 12) [y, m] = [y + 1, 1];
    }
    return list;
  });
  // A bank hands out its bookings from some day on, so the first month is often only half there.
  const complete = createMemo(() => recorded().slice(-6).filter((m, i, list) => m !== thisMonth() && (list.length < recorded().length || i > 0 || Number(first().slice(8)) <= 3)));
  return { recorded, complete };
});
/** Every month since the first booking, up to the running one. */
export const history = recorded;
/** The last six of them. */
export const months = () => recorded().slice(-6);
/** Those of the last six that are over and fully recorded. They decide what counts as usual. */
export const finished = complete;
