import { expect, test, vi } from "vitest";
import { lookOf } from "./bank-tile.tsx";
import { chainOf } from "./coins.tsx";

vi.mock("./ui.tsx", () => ({}));
vi.mock("./glyph.tsx", () => ({}));

const signOf = (address: string) => chainOf(address)?.sign;

test("an address says which coin it belongs to", () => {
  expect(signOf("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4")).toBe("BTC");
  expect(signOf("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa")).toBe("BTC");
  expect(signOf("ltc1qw508d6qejxtdg4y5r3zarvary0c5xw7kgmn4n9")).toBe("LTC");
  expect(signOf("9WzDXwBbmkg8ZTbNMqUxvQRAyrZzDsGYdLVL9zYtAWWM")).toBe("SOL");
  expect(signOf("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed")).toBe("ETH");
});
test("capitals from a QR code are the same address, with or without a zero in it", () => {
  expect(signOf("BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4")).toBe("BTC");
  expect(signOf("BC1QW5Z8D6QEJXTDG4Y5R3ZARVARYZC5XW7KV8F3T4")).toBe("BTC");
  expect(signOf("LTC1QW5Z8D6QEJXTDG4Y5R3ZARVARYZC5XW7KGMN4N9")).toBe("LTC");
  expect(signOf("BC1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4")).toBeUndefined();
});
test("a second account at an exchange looks like the first and keeps its number", () => {
  expect(lookOf("Kraken 2").mark).toBe(lookOf("Kraken").mark);
  expect(lookOf("Trade Republic 2")).toEqual({ ...lookOf("Trade Republic"), word: undefined });
  expect(lookOf("Sparkasse 2")).toEqual(lookOf("Sparkasse"));
});
