import { others } from "./persons.ts";
import { state, type Landed } from "./state.ts";
import { byHand, fresh } from "./whose.ts";

const query = new URLSearchParams(location.search);
/** What a bank has sent the browser back with. It is read once, since the address would keep it. `known` is the number of the newest account from before, where the bank brings one that is new. */
export const cameBack = { bank: query.get("bank"), trouble: query.get("trouble"), known: query.get("known") };
if (cameBack.bank || cameBack.trouble) history.replaceState(null, "", location.pathname + location.hash);

/** The bank that was just allowed. Anybody can write a link that says so, and it only counts for one the user has. */
export const allowed = () => state.banks.find((b) => b.name === cameBack.bank)?.name;
/** Where the bank has just sent the user back with an account there is something to ask about. Whatever is new then is from this bank. */
export function landed(): Landed | undefined {
  const bank = allowed();
  if (!bank || cameBack.known === null || !(byHand().length || others().length)) return;
  const known = Number(cameBack.known);
  return Number.isInteger(known) && fresh(known).every((a) => a.bank === bank) ? { bank, known } : undefined;
}
