import { expect, test, vi } from "vitest";
import { answer, booking } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { state, sync } = await import("./state.ts");
const { arriving, holders, keepsFeeds, standing } = await import("./standing.ts");
const { goalLine } = await import("./goal-end.ts");

const account = (id: string, name: string, more = {}) => ({ id, name, bank: null, balance: 100000, kind: "sparen", ...more });
const rate = (day: string) => ({ ...booking(day, "Sparrate"), day, amount: -10000 });
/** Fills the page with one goal that gets 100 euros a month of a booking last seen on this day. */
async function goalFedOn(day: string, accounts = [account("1", "Tagesgeld")]) {
  const goal = { id: "1", name: "Urlaub", art: "strand", target: 100000, saved: 10000, monthly: 10000, account: "1", feeds: [{ key: "Sparrate|1", amount: 10000 }] };
  vi.stubGlobal("fetch", async () => Response.json(answer({ accounts, goals: [goal], bookings: [rate(day)] })));
  await sync();
  return state.goals[0];
}

test("a goal promises only what still arrives", async () => {
  const fed = await goalFedOn("2026-12-01");
  expect([arriving(fed), goalLine(fed)]).toEqual([100, "fertig im September 2027"]);
  const stopped = await goalFedOn("2026-10-01");
  expect([arriving(stopped), goalLine(stopped)]).toEqual([0, "zurzeit kommt nichts dazu"]);
});

test("a goal keeps its feeds on its account and where their money ends up", async () => {
  const goal = await goalFedOn("2026-12-01");
  const transfer = { ...goal, feeds: [{ key: "Sparrate|1>2", amount: 100 }] };
  expect(["1", "2", "3"].map((id) => keepsFeeds(transfer, id))).toEqual([true, true, false]);
  expect(keepsFeeds({ ...goal, feeds: undefined }, "1")).toBe(false);
});

test("a goal on an archived account can still be moved", async () => {
  await goalFedOn("2026-12-01", [account("1", "Tagesgeld", { archived: true }), account("2", "Neu"), account("3", "Depot", { kind: "depot" })]);
  expect(holders("1").map((a) => a.name)).toEqual(["Tagesgeld", "Neu"]);
  expect(holders().map((a) => a.name)).toEqual(["Neu"]);
});

test("money that goes aside in the same amount for three months is a standing order", async () => {
  const save = { name: "Sparen", kind: "save", art: null, hue: 1, limit: null, subs: [] };
  const rates = ["2026-11-02", "2026-10-02", "2026-09-02"].map((day) => ({ ...rate(day), category: "Sparen" }));
  vi.stubGlobal("fetch", async () => Response.json(answer({ categories: [save], bookings: [...rates, { ...rate("2026-11-03"), name: "Einmal", category: "Sparen" }] })));
  await sync();
  expect(standing()).toMatchObject([{ key: "Sparrate|1", amount: 100, lands: "1", b: { day: "2026-11-02" } }]);
});
