import { joined } from "./format.ts";
import { t } from "./i18n.ts";

/** Somebody whose second factor did not come along with a backup. */
export interface Unguarded { name: string; owner: boolean }
export const withoutFactor = (people: Unguarded[]) => people.length
  ? ` ${t("Two-factor authentication is now off for {people}. It can be set up again under Settings > Lock.", { people: joined(people.map((p) => (p.owner ? t("you") : p.name))) })}`
  : "";
