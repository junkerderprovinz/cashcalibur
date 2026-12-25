import type { Account } from "./data.ts";
import { over } from "./rhythm.ts";
import { state } from "./state.ts";

/** Says what is deleted with an account and what stays behind without it. */
export function whatGoes(a: Account, cut: string | null) {
  const mine = state.bookings.filter((b) => b.account === a.id);
  const goals = state.goals.filter((g) => g.account === a.id).length;
  const elsewhere = new Set(state.bookings.filter((b) => b.account !== a.id).map((b) => b.contract));
  const contracts = state.contracts.filter((c) => mine.some((b) => b.contract === c.name) && !elsewhere.has(c.name) && !over(c)).length;
  return [
    mine.length ? `${mine.length === 1 ? "Die Buchung dieses Kontos verschwindet" : `Die ${mine.length} Buchungen dieses Kontos verschwinden`} mit, auch aus der Auswertung.` : "Auf diesem Konto gibt es keine Buchungen.",
    ...(goals ? [goals === 1 ? "Ein Sparziel darauf verschwindet auch." : `${goals} Sparziele darauf verschwinden auch.`] : []),
    ...(cut ? [`Die Verbindung zu ${cut} wird getrennt.`] : []),
    ...(contracts ? [contracts === 1 ? "Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit." : `${contracts} Verträge wurden nur hier abgebucht. Sie bleiben und zählen weiter mit.`] : []),
  ].join(" ");
}

/** What archiving an account would keep, or nothing where there is nothing on it. */
export function whatStays(a: Account) {
  const kept = [...(state.bookings.some((b) => b.account === a.id) ? ["Buchungen"] : []), ...(state.goals.some((g) => g.account === a.id) ? ["Sparziele"] : [])];
  return kept.length ? `Alle ${kept.join(" und ")} bleiben erhalten` : undefined;
}
