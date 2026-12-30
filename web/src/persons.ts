import type { Account, Person } from "./data.ts";
import { joined } from "./format.ts";
import { t } from "./i18n.ts";
import { state } from "./state.ts";

export const nameOf = (p: Person) => p.name || (p.id === state.person.id ? t("You") : t("No name"));
/** Where the picture of a person lies, if there is one. A picture that is not saved yet is its own address. */
export const portraitOf = (p: Person) => (p.photo?.startsWith("data:") ? p.photo : p.photo && `/api/people/${p.id}/photo?v=${p.photo}`);
/** The user, if they have built a figure of themselves. */
export const ownFigure = () => state.people.find((p) => p.id === state.person.id && p.figure && p.photo);
export const others = () => state.people.filter((p) => p.id !== state.person.id);
/** The names behind the people who see an account. */
export const seers = (shared: string[]) => joined(others().filter((p) => shared.includes(p.id)).map(nameOf)) || t("Only me");
/** Who an account is shared with, whether they have answered or not. */
export const given = (a: Account) => [...(a.shared ?? []), ...(a.asked ?? [])];
/** The same in words, for the row that leads there. */
export function sharedWith(a: Account) {
  const names = seers(a.shared ?? []);
  if (!a.asked?.length) return names;
  const people = seers(a.asked);
  return a.shared?.length ? t("{names}, waiting for {people}", { names, people }) : t("Waiting for {people}", { people });
}
/** What a person has said to these accounts, if that is worth a word. */
export function answerOf(person: string, accounts: Account[]) {
  if (accounts.some((a) => a.asked?.includes(person))) return t("Hasn't answered yet");
  return accounts.some((a) => a.declined?.includes(person)) ? t("Doesn't want to see it") : undefined;
}
/** Says who shares an account with me. My own needs no words. */
export function heldBy(a: Account) {
  const holder = others().find((p) => p.id === a.holder);
  return holder && (holder.name ? t("Shared by {person}", { person: holder.name }) : t("Shared with you"));
}
