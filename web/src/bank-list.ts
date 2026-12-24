/** A bank as Enable Banking lists it. */
export interface Listed { name: string; country: string; personal: boolean; business: boolean; connected: string | null }

/** Banks that hand out less than the rest. `file` ones have no way in at all, so their export is read instead. */
export const BANK_LIMITS: Record<string, { short: string; text: string; file?: boolean }> = {
  "Trade Republic": { short: "nur Beträge und Datum", text: "Trade Republic gibt über diesen Weg nur Betrag und Datum heraus. Namen und Depot kommen dazu, wenn du den CSV-Export der App einliest." },
  "Scalable Capital": { short: "nur mit CSV-Export", text: "", file: true },
};

const words = (text: string) => text.toLowerCase().split(/\s+/).filter(Boolean);
const fits = (name: string, find: string) => words(find).every((w) => name.toLowerCase().includes(w));
/** The banks that can only be read from a file, as far as the search means them. */
export const fileOnly = (find: string) => Object.keys(BANK_LIMITS).filter((name) => BANK_LIMITS[name].file && fits(name, find));

/** More than anybody scrolls through. Whoever does not find their bank types on. */
const SHOWN = 40;
const { compare } = new Intl.Collator("de");
/** Those of the home country come first, then whatever begins with what was typed. */
export function findBanks(list: Listed[], find: string, home: string) {
  const start = find.trim().toLowerCase();
  const place = (b: Listed) => (b.country === home ? 0 : 2) + (b.name.toLowerCase().startsWith(start) ? 0 : 1);
  return list.filter((b) => fits(b.name, find) && !BANK_LIMITS[b.name]?.file).sort((a, b) => place(a) - place(b) || compare(a.name, b.name)).slice(0, SHOWN);
}
