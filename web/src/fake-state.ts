import type { Booking } from "./data.ts";
import type { Reply } from "./wire.ts";

/** An answer of the server for tests, with nothing in it but what they name. */
export const answer = (more: Partial<Record<keyof Reply, unknown>> = {}) => ({
  rev: 1, full: true, today: "2026-12-24", currency: "EUR", person: { id: "1", name: "", owner: true }, bookings: [], gone: [], accounts: [], crossings: [], banks: [], categories: [], contracts: [], candidates: [], rules: [],
  goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], worth: [], people: [], offers: [], prefs: {}, ki: {}, locked: true, ...more,
});
export const booking = (id: string, name: string) => ({ id, day: "2026-12-20", name, amount: -1200, category: null, account: "1" });

/** What the browser keeps for the page. */
export function shelf() {
  const kept = new Map<string, string>();
  return { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => { kept.set(key, value); }, removeItem: (key: string) => { kept.delete(key); } };
}

/** Counts how often the names of these bookings are read, which shows whether each is compared with all the others. */
export function readsOf(bookings: Booking[]) {
  let reads = 0;
  for (const b of bookings) {
    const { name } = b;
    Object.defineProperty(b, "name", { get: () => { reads++; return name; } });
  }
  return () => reads;
}
