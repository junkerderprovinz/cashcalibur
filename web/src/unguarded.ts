import { joined } from "./format.ts";

/** Somebody whose second factor did not come along with a backup. */
export interface Unguarded { name: string; owner: boolean }
export const withoutFactor = (people: Unguarded[]) => people.length
  ? ` Bei ${joined(people.map((p) => (p.owner ? "dir" : p.name)))} ist die Zwei-Faktor-Authentifizierung jetzt aus. Neu einrichten lässt sie sich unter Einstellungen > Sperre.`
  : "";
