import { expect, test, vi } from "vitest";
import { answer, booking } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { sync } = await import("./state.ts");
const { ahead } = await import("./forecast.ts");

const contract = (name: string, account?: string) => ({ id: name, name, amount: 16943, day: 1, next: "2027-01-01", account, category: null, from: "2026-01", notice: "", remind: false });

test("a contract leaves the account of its debits, or the main one while there are none", async () => {
  const account = (id: string, name: string) => ({ id, name, bank: null, balance: 100000, kind: "giro" });
  const reply = answer({
    accounts: [account("1", "Girokonto"), account("2", "Gemeinschaftskonto")],
    contracts: [contract("Autokredit"), contract("Strom", "2")],
    bookings: [booking("7", "Stadtwerke")],
  });
  vi.stubGlobal("fetch", async () => Response.json(reply));
  await sync();
  const taken = (id: string) => new Set(ahead(id).flatMap((d) => d.list.map((e) => e.name)));
  expect([taken("1"), taken("2")]).toEqual([new Set(["Autokredit"]), new Set(["Strom"])]);
});
