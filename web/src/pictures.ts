import { PICTURES, type Art, type Booking } from "./data.ts";
import { language, named } from "./i18n.ts";
import { PICTURES as ENGLISH } from "./languages/pictures.ts";
import { RESERVE } from "./reserve-list.ts";
import { state } from "./state.ts";
import { noteOf } from "./store.ts";

/** Where a picture lies. A name can come from somebody else, so nothing but a plain one gets into the address. */
export const addressOf = (art: Art | null) => (art && /^[a-z0-9-]+$/.test(art) ? `/kat/weich-${art}.webp` : undefined);

/** What a picture or a group of them is called. The ones of the subcategories go by the names of those. */
export const pictureName = (name: string) => (language === "de" ? name : ENGLISH[name] ?? named(name));

const wordsIn = (s: string) => s.toLowerCase().split(/[^\p{L}]+/u).filter(Boolean);
const NAMED = [...PICTURES, ...RESERVE.flatMap(([, list]) => list)].map(([art, name]) => ({ art, words: wordsIn(name) }));
const COUNTRIES = NAMED.filter((p) => p.art.startsWith("i-"));
/** The picture whose whole name stands in the text. */
const namedIn = (text: string, among: typeof NAMED) => { const all = wordsIn(text); return among.find((p) => p.words.every((w) => all.includes(w)))?.art; };

/** The picture of what was bought: the user's own, then a country or a thing the booking names, then that of its journey. Without one its category speaks for it. */
export function pictureOf(b: Booking): Art | undefined {
  if (b.art || b.route || b.fix) return b.art;
  const note = noteOf(b).text;
  const found = namedIn(`${b.name} ${note} ${b.purpose ?? ""}`, COUNTRIES) ?? namedIn(note, NAMED) ?? (state.ki.on && state.ki.notes && b.note === undefined ? b.hintArt : undefined);
  const trip = b.category === "Freizeit & Reisen" ? state.projects.find((p) => p.id === b.project)?.art : undefined;
  return found ?? (trip?.startsWith("i-") ? trip : undefined);
}
