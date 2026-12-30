import { named } from "./i18n.ts";

/** What a search can find something by: the name it is stored under and the one on the screen, where that is another. */
export const bothNames = (stored?: string | null) => (stored ? [...new Set([stored, named(stored)])] : []);
/** Whether a typed name belongs to something that is stored already. */
export const means = (typed: string, stored: string) => bothNames(stored).some((n) => n.toLowerCase() === typed.toLowerCase());
/** The name to store for what stands in a field: the one it had, unless somebody typed another. */
export const kept = (typed: string, was?: string) => (was !== undefined && typed === named(was) ? was : typed);
