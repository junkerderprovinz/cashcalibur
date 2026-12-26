import { thisMonth } from "./calendar.ts";
import type { Account, Contract } from "./data.ts";
import { joined } from "./format.ts";
import { nameOf, others } from "./persons.ts";
import { state } from "./state.ts";

/** The contracts that only this account was debited for and that go on without it. Those of loans always do. */
export function onlyHere(a: Account) {
  const [here, elsewhere] = [true, false].map((mine) => new Set(state.bookings.filter((b) => (b.account === a.id) === mine).map((b) => b.contract)));
  const list = state.contracts.filter((c) => here.has(c.name) && !elsewhere.has(c.name) && !(c.until && c.until < thisMonth()));
  const ofLoan = (c: Contract) => state.loans.some((l) => l.name === c.name);
  return { free: list.filter((c) => !ofLoan(c)).length, loans: list.filter(ofLoan).length };
}

/** Says what is deleted with an account and what stays behind without it. `along` takes the contracts with it. */
export function whatGoes(a: Account, cut: string | null, along = false) {
  const mine = state.bookings.filter((b) => b.account === a.id);
  const goals = state.goals.filter((g) => g.account === a.id && !g.joint).length;
  const { free, loans } = onlyHere(a);
  const gone = along ? free : 0;
  const left = along ? 0 : free + loans;
  const seeing = others().filter((p) => a.shared?.includes(p.id)).map(nameOf);
  return [
    mine.length ? `${mine.length === 1 ? "Die Buchung dieses Kontos verschwindet" : `Die ${mine.length} Buchungen dieses Kontos verschwinden`} mit, auch aus der Auswertung.` : "Auf diesem Konto gibt es keine Buchungen.",
    ...(seeing.length ? [`Auch ${joined(seeing)} ${seeing.length === 1 ? "sieht" : "sehen"} es dann nicht mehr.`] : []),
    ...(goals ? [goals === 1 ? "Ein Sparziel darauf verschwindet auch." : `${goals} Sparziele darauf verschwinden auch.`] : []),
    ...(cut ? [`Die Verbindung zu ${cut} wird getrennt.`] : []),
    ...(left ? [left === 1 ? "Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit." : `${left} Verträge wurden nur hier abgebucht. Sie bleiben und zählen weiter mit.`] : []),
    ...(gone ? [gone === 1 ? "Ein Vertrag wurde nur hier abgebucht. Er verschwindet auch." : `${gone} Verträge wurden nur hier abgebucht. Sie verschwinden auch.`] : []),
    ...(along && loans ? [loans === 1 ? "Der Vertrag eines Kredits bleibt und zählt weiter mit." : `${loans} Verträge von Krediten bleiben und zählen weiter mit.`] : []),
  ].join(" ");
}

/** What archiving an account would keep, or nothing where there is nothing on it. */
export function whatStays(a: Account) {
  const kept = [...(state.bookings.some((b) => b.account === a.id) ? ["Buchungen"] : []), ...(state.goals.some((g) => g.account === a.id) ? ["Sparziele"] : [])];
  return kept.length ? `Alle ${kept.join(" und ")} bleiben erhalten` : undefined;
}
