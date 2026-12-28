import { createMemo, createRoot } from "solid-js";
import { state } from "./state.ts";

export const today = () => state.today;
export const thisMonth = () => today().slice(0, 7);

/** A stored booking can have a day from long before, and the months since then would run into thousands. */
const EARLIEST = "1900";

const { recorded, partial, complete } = createRoot(() => {
  const first = createMemo(() => {
    const oldest = state.bookings.findLast((b) => b.day >= EARLIEST)?.day ?? today();
    return oldest < today() ? oldest : today();
  });
  const recorded = createMemo(() => {
    const list: string[] = [];
    let [y, m] = first().split("-").map(Number);
    for (let at = first().slice(0, 7); at <= thisMonth(); at = `${y}-${String(m).padStart(2, "0")}`) {
      list.push(at);
      if (++m > 12) [y, m] = [y + 1, 1];
    }
    return list;
  });
  const partial = (month: string) => month === recorded()[0] && Number(first().slice(8)) > 3;
  const complete = createMemo(() => recorded().slice(-6).filter((m) => m !== thisMonth() && !partial(m)));
  return { recorded, partial, complete };
});
/** A bank hands out its bookings from some day on, so the first month is often only half there. */
export const isPartial = partial;
/** Every month since the first booking, up to the running one. */
export const history = recorded;
/** The last six of them. */
export const months = () => recorded().slice(-6);
/** Those of the last six that are over and fully recorded. They decide what counts as usual. */
export const finished = complete;
