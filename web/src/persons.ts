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
/** Who an account is shared with, whether they have answered or not. */
export const given = (a: Account) => [...(a.shared ?? []), ...(a.asked ?? [])];
/** The same in words, for the row that leads there. */
export function sharedWith(a: Account) {
  const waiting = a.asked?.length ? `${a.shared?.length ? ", wartet" : "Wartet"} auf ${seers(a.asked)}` : "";
  return a.shared?.length || !waiting ? seers(a.shared ?? []) + waiting : waiting;
}
/** What a person has said to these accounts, if that is worth a word. */
export function answerOf(person: string, accounts: Account[]) {
  if (accounts.some((a) => a.asked?.includes(person))) return "Hat noch nicht geantwortet";
  return accounts.some((a) => a.declined?.includes(person)) ? "Möchte es nicht sehen" : undefined;
}
/** Says who shares an account with me. My own needs no words. */
export function heldBy(a: Account) {
  const holder = others().find((p) => p.id === a.holder);
  return holder && (holder.name ? `Von ${holder.name}` : "Für dich freigegeben");
}
