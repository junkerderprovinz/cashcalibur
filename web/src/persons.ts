import type { Account, Person } from "./data.ts";
import { joined } from "./format.ts";
import { state } from "./state.ts";

export const nameOf = (p: Person) => p.name || (p.id === state.person.id ? "Du" : "Ohne Namen");
export const others = () => state.people.filter((p) => p.id !== state.person.id);
/** The names behind the people who see an account. */
export const seers = (shared: string[]) => joined(others().filter((p) => shared.includes(p.id)).map(nameOf)) || "Nur ich";
/** Says who shares an account with me. My own needs no words. */
export function heldBy(a: Account) {
  const holder = others().find((p) => p.id === a.holder);
  return holder && (holder.name ? `Von ${holder.name}` : "Für dich freigegeben");
}
