import { beforeEach, expect, test, vi } from "vitest";
import type { Account, Booking, Crossing, Person } from "./data.ts";
import { between, crossingOf, question, settleCrossing, transferTo, unclear } from "./crossings.ts";

const { shared, act } = vi.hoisted(() => ({
  shared: { person: { id: "1" }, people: [] as Person[], today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[], crossings: [] as Crossing[], toast: null as string | null },
  act: vi.fn(async (_: unknown) => null),
}));
vi.stubGlobal("window", globalThis);
vi.mock("./state.ts", () => ({ state: shared, act, lastUndo: "back", set: (patch: object) => Object.assign(shared, patch) }));

const person = (id: string, name: string): Person => ({ id, name, owner: id === "1", joined: true });
const account = (id: string, name: string, holder: string): Account => ({ id, holder, name, bank: null, connected: false, balance: 0, kind: "giro" });
const asked: Crossing = { account: "1", other: "2", moves: null, bookings: ["7", "8"] };
beforeEach(() => {
  shared.people = [person("1", "Alex"), person("2", "Mara")];
  shared.accounts = [account("1", "Giro", "1"), account("2", "Haushalt", "2")];
  shared.crossings = [asked, { ...asked, other: "3", moves: false, bookings: ["9"] }];
});

test("asks about a pair of accounts once, however many payments there are", () => {
  expect(unclear()).toEqual([asked]);
  expect([between(asked), question(asked), transferTo(asked)]).toEqual(["Von Giro an Haushalt", "Ist das eine Ausgabe, etwa für die Miete, oder nur eine Umbuchung? Haushalt ist von Mara.", "Umbuchung an Haushalt"]);
});
test("asks without a name where the holder has none", () => {
  shared.people[1].name = "";
  expect(question(asked)).toBe("Ist das eine Ausgabe, etwa für die Miete, oder nur eine Umbuchung?");
});
test("finds what was said about the payment in a window", () => {
  expect([crossingOf({ id: "9" } as Booking)?.moves, crossingOf({ id: "5" } as Booking)]).toEqual([false, undefined]);
});
test.each([[true, "Zahlungen an Haushalt sind Umbuchungen, auch die bisherigen."], [false, "Zahlungen an Haushalt zählen als Ausgaben, auch die bisherigen."]])("sends %j for the pair and says so", async (moves, said) => {
  await settleCrossing(asked, moves);
  expect(act).toHaveBeenLastCalledWith({ do: "crossing", account: "1", other: "2", moves });
  expect(shared.toast).toBe(said);
});
