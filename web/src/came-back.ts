import { batch, createSignal } from "solid-js";
import { others } from "./persons.ts";
import { state, sync, type Landed } from "./state.ts";
import { byHand, fresh } from "./whose.ts";
import { ask, type Refused } from "./wire.ts";

const query = new URLSearchParams(location.search);
const LEFT = "cashcalibur-to-bank";
/** The code a bank has sent this browser back with. It stays in the address until it is used, since a phone may drop the page while somebody looks for the app. */
const [code, setCode] = createSignal(query.get("arrived")?.match(/^\d{6}$/)?.[0] ?? null);
/** Whether this device has sent somebody to a bank and waits for them, who may come back in another browser. */
const [waiting, setWaiting] = createSignal(localStorage.getItem(LEFT) !== null);
/** How it went at the bank. `known` is the number of the newest account from before, where the bank brings one that is new. */
const [cameBack, setCameBack] = createSignal<{ bank?: string; known?: string | null; trouble?: string }>({ trouble: query.get("trouble") ?? undefined });
const clean = () => history.replaceState(null, "", location.pathname + location.hash);
if (cameBack().trouble) clean();
export { cameBack, code };

export function leaving() {
  localStorage.setItem(LEFT, "true");
  setWaiting(true);
}
/** Lets go of a consent, whether it was used or not. */
export function drop() {
  if (code()) clean();
  localStorage.removeItem(LEFT);
  batch(() => { setCode(null); setWaiting(false); });
}

/** What stands in front of the app: the code for another browser, the question whether to connect, that nothing waits here for whoever is signed in, or the field for the code. */
type Arrival = "show" | "confirm" | "nothing" | "enter" | undefined;
const now = (): Arrival => {
  const arrived = state.consent !== undefined;
  if (code()) return state.stage === "locked" ? "show" : state.stage !== "ready" ? undefined : arrived ? "confirm" : "nothing";
  return state.stage === "ready" && waiting() && arrived ? "enter" : undefined;
};
const [held, setHeld] = createSignal<Arrival>();
export const arrival = () => held() ?? now();

/** What leaves the consent as it is, so that another try can work. */
const AGAIN = ["confirmation_wrong", "offline", "signed_out"];
/** Has the server take the consent. Resolves to the reason where somebody can try once more. */
export async function confirmBank(typed: string) {
  // The news that the consent is gone can be here before the answer.
  setHeld(now());
  try {
    const { bank, known } = await ask<{ bank: string; known: string | null }>("POST", "enable/confirm", { code: typed });
    await sync();
    batch(() => { setCameBack({ bank, known }); drop(); });
  } catch (e) {
    const why = (e as Refused).code;
    if (AGAIN.includes(why)) return why;
    batch(() => { setCameBack({ trouble: why }); drop(); });
  } finally {
    setHeld(undefined);
  }
}

/** The bank that was just allowed, if it is here. */
export const allowed = () => state.banks.find((b) => b.name === cameBack().bank)?.name;
/** Where the bank has just sent the user back with an account there is something to ask about. Whatever is new then is from this bank. */
export function landed(): Landed | undefined {
  const bank = allowed();
  const newest = cameBack().known ?? null;
  if (!bank || newest === null || !(byHand().length || others().length)) return;
  const known = Number(newest);
  return fresh(known).every((a) => a.bank === bank) ? { bank, known } : undefined;
}
