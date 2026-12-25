import { beforeEach, expect, test, vi } from "vitest";
import type { Account } from "./data.ts";
import { price } from "./format.ts";
import { doubts, worthText } from "./prices.ts";
import { state } from "./state.ts";

vi.mock("./state.ts", () => ({ state: { today: "2026-05-20", currency: "EUR", bookings: [], positions: [], coins: {}, prefs: {} } }));

const NOW = new Date(2026, 4, 20, 15, 0).getTime();
const coin = (name: string, price: number, hours = 0) => ({ name, price, at: new Date(NOW - hours * 3_600_000).toISOString() });
const wallet = (coins: Account["coins"], balance = 0): Account => ({ id: "1", holder: "1", name: "Wallet", bank: "Bitcoin-Adresse", connected: true, balance, kind: "krypto", coins });
const plain = (text: string) => text.replace(/\u00a0/g, " ");

beforeEach(() => { Object.assign(state.coins, { BTC: coin("Bitcoin", 50_000), ETH: coin("Ethereum", 2000, 1) }); });

test("a wallet without a known price says so and claims no sum", () => {
  const a = wallet([["SHIB", 10]]);
  expect(worthText(a)).toBe("unbekannt");
  expect(doubts([a], NOW)).toEqual(["Für SHIB fehlt der Kurs"]);
});
test("a sum names the coins that are missing in it", () => {
  const a = wallet([["BTC", 0.5], ["SHIB", 10], ["PEPE", 1]]);
  expect(plain(worthText(a))).toBe("25.000,00 €");
  expect(doubts([a], NOW)).toEqual(["Ohne SHIB und PEPE, dafür fehlt der Kurs"]);
  expect(doubts([a, wallet([["BONK", 1], ["PEPE", 1]])], NOW)).toEqual(["Ohne 3 Coins, dafür fehlt der Kurs"]);
});
test("an empty wallet and one with fresh prices leave no doubt", () => {
  expect(plain(worthText(wallet([])))).toBe("0,00 €");
  expect(doubts([wallet([]), wallet([["BTC", 1], ["ETH", 1]])], NOW)).toEqual([]);
});
test("prices from hours ago are dated", () => {
  state.coins.ETH = coin("Ethereum", 2000, 24);
  expect(doubts([wallet([["BTC", 1], ["ETH", 1]])], NOW)).toEqual(["Kurse von ETH zuletzt abgerufen gestern, 15:00"]);
  state.coins.BTC = coin("Bitcoin", 50_000, 7);
  expect(doubts([wallet([["BTC", 1], ["ETH", 1]])], NOW)).toEqual(["Kurse zuletzt abgerufen gestern, 15:00"]);
  expect(doubts([wallet([["BTC", 1]])], NOW)).toEqual(["Kurse zuletzt abgerufen heute, 08:00"]);
});
test("a price keeps the digits that make it one", () => {
  expect([0.0000085, 0.00123456, 0.5, 1.2345, 0].map((n) => plain(price(n)))).toEqual(["0,0000085 €", "0,001235 €", "0,50 €", "1,23 €", "0,00 €"]);
});
