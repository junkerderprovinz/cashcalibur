import { createSignal } from "solid-js";

/** Tells a button to rest while its work is under way. */
export function useBusy() {
  const [busy, setBusy] = createSignal(false);
  const run = async <T>(work: () => Promise<T>): Promise<T> => {
    setBusy(true);
    try { return await work(); } finally { setBusy(false); }
  };
  return { busy, run };
}
