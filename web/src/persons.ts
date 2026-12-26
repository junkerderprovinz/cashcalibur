import type { Account, Person } from "./data.ts";
import { joined } from "./format.ts";
import { state } from "./state.ts";

export const nameOf = (p: Person) => p.name || (p.id === state.person.id ? "Du" : "Ohne Namen");
/** Where the picture of a person lies, if there is one. A picture that is not saved yet is its own address. */
export const portraitOf = (p: Person) => (p.photo?.startsWith("data:") ? p.photo : p.photo && `/api/people/${p.id}/photo?v=${p.photo}`);
/** The user, if they have built a figure of themselves. */
export const ownFigure = () => state.people.find((p) => p.id === state.person.id && p.figure && p.photo);
export const others = () => state.people.filter((p) => p.id !== state.person.id);
/** The names behind the people who see an account. */
export const seers = (shared: string[]) => joined(others().filter((p) => shared.includes(p.id)).map(nameOf)) || "Nur ich";
/** Says who shares an account with me. My own needs no words. */
export function heldBy(a: Account) {
  const holder = others().find((p) => p.id === a.holder);
  return holder && (holder.name ? `Von ${holder.name}` : "Für dich freigegeben");
}
