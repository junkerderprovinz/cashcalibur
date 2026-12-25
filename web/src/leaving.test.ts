import { expect, test, vi } from "vitest";
import type { Account, Booking } from "./data.ts";
import { whatGoes, whatStays } from "./leaving.ts";

const { shared } = vi.hoisted(() => ({ shared: { today: "2026-05-20", bookings: [] as Partial<Booking>[], goals: [] as { account: string }[], contracts: [...["Handy", "Strom", "Verein"].map((name) => ({ name, next: "2026-06-01" })), { name: "Fitness" }] } }));
vi.mock("./state.ts", () => ({ state: shared }));
const account = { id: "1", name: "Tagesgeld" } as Account;

test("deleting an account names the goals that go and the contracts that stay", () => {
  shared.goals = [{ account: "1" }, { account: "1" }, { account: "2" }];
  expect(whatGoes(account, null)).toBe("Auf diesem Konto gibt es keine Buchungen. 2 Sparziele darauf verschwinden auch.");
  expect(whatStays(account)).toBe("Alle Sparziele bleiben erhalten");

  shared.goals.pop();
  shared.goals.pop();
  shared.bookings = [{ account: "1", contract: "Handy" }, { account: "1", contract: "Strom" }, { account: "1", contract: "Fitness" }, { account: "2", contract: "Strom" }];
  expect(whatGoes(account, "Hafenbank")).toBe("Die 3 Buchungen dieses Kontos verschwinden mit, auch aus der Auswertung. Ein Sparziel darauf verschwindet auch. Die Verbindung zu Hafenbank wird getrennt. Ein Vertrag wurde nur hier abgebucht. Er bleibt und zählt weiter mit.");
  expect(whatStays(account)).toBe("Alle Buchungen und Sparziele bleiben erhalten");
});
test("an account with nothing on it takes nothing along", () => {
  Object.assign(shared, { bookings: [], goals: [] });
  expect([whatGoes(account, null), whatStays(account)]).toEqual(["Auf diesem Konto gibt es keine Buchungen.", undefined]);
});
