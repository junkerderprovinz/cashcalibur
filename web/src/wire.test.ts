import { expect, test, vi } from "vitest";
import { ask, fromCents, readReply, toCents, type Reply } from "./wire.ts";

test("sums become euros and go back as whole cents", () => {
  const goal = { name: "Rad", target: 120050, feeds: [{ key: "a", amount: 1999 }], account: "3" };
  expect(fromCents(goal)).toEqual({ name: "Rad", target: 1200.5, feeds: [{ key: "a", amount: 19.99 }], account: "3" });
  expect(toCents(fromCents(goal))).toEqual(goal);
  expect(toCents({ amount: 0.1 + 0.2 })).toEqual({ amount: 30 });
});

test("rates, days and pieces are left alone", () => {
  expect(fromCents({ rate: 3.5, day: 12, coins: [["BTC", 0.5]], every: 3 })).toEqual({ rate: 3.5, day: 12, coins: [["BTC", 0.5]], every: 3 });
});

test("prices of shares and coins stay as they came", () => {
  const list = { bookings: [], accounts: [], categories: [], contracts: [], candidates: [], goals: [], loans: [], projects: [], upcoming: [{ day: "2026-12-30", name: "Gehalt", amount: 294000 }], worth: [] };
  const reply = readReply({ ...list, positions: [{ price: 118.42 }], coins: { BTC: { price: 82400 } } } as unknown as Reply);
  expect(reply.positions[0].price).toBe(118.42);
  expect(reply.coins.BTC.price).toBe(82400);
  expect(reply.upcoming[0]).toMatchObject({ id: "2026-12-30 Gehalt", amount: 2940, account: "" });
});

test("a refusal that comes late, after the answer has begun, is still one", async () => {
  vi.stubGlobal("fetch", async () => new Response('   {"error":"ki_unclear"}', { headers: { "content-type": "application/json" } }));
  await expect(ask("POST", "ki/receipt")).rejects.toMatchObject({ code: "ki_unclear" });
  vi.unstubAllGlobals();
});
