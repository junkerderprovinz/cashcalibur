import { PICTURES, type Art } from "./data.ts";
import { RESERVE } from "./reserve-list.ts";

/** Lower case and without accents, so that a search finds "Café" by "cafe". */
export const plain = (s: string) => s.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
/** The pictures beyond the usual ones, each with the group it is in. */
export const SPARE = RESERVE.flatMap(([group, list]) => list.map((art) => ({ group, art })));

/** The picture that fits a name best, if any does. */
export function guess(name: string): Art | null {
  const words = plain(name).split(/[^\p{L}]+/u).filter((w) => w.length > 2);
  const own = PICTURES.find(([, , all]) => plain(all).split(" ").some((a) => words.some((w) => w.startsWith(a) || (w.length > 3 && a.startsWith(w)))));
  const spare = (fits: (word: string, w: string) => boolean) => SPARE.find(({ art: [, n, all] }) => plain(`${n} ${all}`).split(/[^\p{L}]+/u).some((a) => words.some((w) => fits(a, w))));
  return own?.[0] ?? spare((a, w) => a === w)?.art[0] ?? spare((a, w) => w.length > 4 && a.startsWith(w))?.art[0] ?? null;
}
