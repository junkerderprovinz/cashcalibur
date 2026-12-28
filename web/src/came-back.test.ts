import { beforeEach, expect, test, vi } from "vitest";
import type { Account, Bank, Person } from "./data.ts";

const { shared } = vi.hoisted(() => ({ shared: { person: { id: "1" }, today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[], banks: [] as Bank[], people: [] as Person[] } }));
vi.mock("./state.ts", () => ({ state: shared }));
vi.stubGlobal("history", { replaceState: () => {} });

/** The page as it opens under this address. */
async function at(search: string) {
  vi.stubGlobal("location", { search, pathname: "/", hash: "" });
  vi.resetModules();
  return import("./came-back.ts");
}
// The first load can take longer than a test may.
await at("");

const account = (id: string, name: string, bank: string | null): Account => ({ id, holder: "1", name, bank, connected: !!bank, balance: 0, kind: "giro" });
beforeEach(() => {
  shared.accounts = [account("1", "Haushalt", null), account("2", "Giro", "Nordbank"), account("3", "Giro", "Hafenbank")];
  shared.banks = ["Nordbank", "Hafenbank"].map((name) => ({ name, via: "enable", until: null, synced: null, trouble: null }));
});

test("a bank that was just allowed is asked about with what it has brought", async () => {
  const { allowed, landed } = await at("?bank=Hafenbank&known=2");
  expect([allowed(), landed()]).toEqual(["Hafenbank", { bank: "Hafenbank", known: 2 }]);
});
test("a bank whose accounts are still on their way is asked about too", async () => {
  shared.accounts = shared.accounts.slice(0, 2);
  expect((await at("?bank=Hafenbank&known=2")).landed()).toEqual({ bank: "Hafenbank", known: 2 });
});
test("a bank that has brought nothing new leaves no question", async () => {
  const { allowed, landed } = await at("?bank=Hafenbank");
  expect([allowed(), landed()]).toEqual(["Hafenbank", undefined]);
});
test("an address that names no bank of the user means nothing", async () => {
  const { allowed, landed } = await at("?bank=Sparhafen&known=0");
  expect([allowed(), landed()]).toEqual([undefined, undefined]);
});
test.each(["0", "1", "-1", "zwei"])("an address with %j as the newest account from before asks about nothing", async (known) => {
  expect((await at(`?bank=Hafenbank&known=${known}`)).landed()).toBeUndefined();
});
