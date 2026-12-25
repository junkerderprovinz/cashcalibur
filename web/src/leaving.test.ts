import { expect, test, vi } from "vitest";
import type { Account, Booking } from "./data.ts";
import { onlyHere, whatGoes, whatStays } from "./leaving.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-05-20", bookings: [] as Partial<Booking>[], goals: [] as { account: string }[], person: { id: "1" }, people: [{ id: "1", name: "Lina" }, { id: "2", name: "Mara" }, { id: "3", name: "Kim" }], loans: [] as { name: string }[], contracts: ["Handy", "Strom", "Verein", "Kredit", "Musik", "Zeitung"].map((name) => ({ name, ...(name === "Zeitung" && { until: "2026-04" }) })) } }));
vi.mock("./state.ts", () => ({ state: shared }));
const account = { id: "1", name: "Tagesgeld" } as Account;

test("deleting an account names the goals that go and the contracts that stay", () => {
  shared.goals = [{ account: "1" }, { account: "1" }, { account: "2" }];
  expect(whatGoes(account, null)).toBe("Auf diesem Konto gibt es keine Buchungen. 2 Sparziele darauf verschwinden auch.");
  expect(whatStays(account)).toBe("Alle Sparziele bleiben erhalten");

  shared.goals.pop();
  shared.goals.pop();
  shared.bookings = [{ account: "1", contract: "Handy" }, { account: "1", contract: "Strom" }, { account: "1", contract: "Zeitung" }, { account: "2", contract: "Strom" }];
  expect(whatGoes(account, "Hafenbank")).toBe("Die 3 Buchungen dieses Kontos verschwinden mit, auch aus der Auswertung. Ein Sparziel darauf verschwindet auch. Die Verbindung zu Hafenbank wird getrennt. Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit.");
  expect(whatStays(account)).toBe("Alle Buchungen und Sparziele bleiben erhalten");
});
test("only the contracts of loans stay when the others go along", () => {
  Object.assign(shared, { goals: [], loans: [{ name: "Kredit" }], bookings: ["Handy", "Kredit"].map((contract) => ({ account: "1", contract })) });
  const said = (along: boolean) => whatGoes(account, null, along).split("Auswertung. ")[1];
  expect([onlyHere(account), said(false)]).toEqual([{ free: 1, loans: 1 }, "2 Verträge wurden nur hier abgebucht. Sie bleiben und zählen weiter mit."]);
  expect(said(true)).toBe("Ein Vertrag wurde nur hier abgebucht. Er verschwindet auch. Der Vertrag eines Kredits bleibt und zählt weiter mit.");
  shared.bookings.push({ account: "1", contract: "Musik" });
  expect(said(true)).toBe("2 Verträge wurden nur hier abgebucht. Sie verschwinden auch. Der Vertrag eines Kredits bleibt und zählt weiter mit.");
  shared.bookings = [{ account: "1", contract: "Kredit" }];
  expect([onlyHere(account).free, said(false)]).toEqual([0, "Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit."]);
});
test("an account with nothing on it takes nothing along", () => {
  Object.assign(shared, { bookings: [], goals: [] });
  expect([whatGoes(account, null), whatStays(account)]).toEqual(["Auf diesem Konto gibt es keine Buchungen.", undefined]);
});
test("whoever sees an account does so no more once it is deleted", () => {
  Object.assign(shared, { bookings: [], goals: [] });
  expect(whatGoes({ ...account, shared: ["2"] }, null)).toBe("Auf diesem Konto gibt es keine Buchungen. Auch Mara sieht es dann nicht mehr.");
  expect(whatGoes({ ...account, shared: ["2", "3"] }, null)).toBe("Auf diesem Konto gibt es keine Buchungen. Auch Mara und Kim sehen es dann nicht mehr.");
});
