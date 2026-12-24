import { describe, expect, it } from "vitest";
import { coinWorth, stepCoins, type Coin, type Jar } from "./coin-jar.ts";

describe("coins in the glass", () => {
  it("stand for one euro while there is little", () => {
    expect([coinWorth(0), coinWorth(80)]).toEqual([1, 1]);
  });
  it("stand for more as the sum grows", () => {
    expect([coinWorth(81), coinWorth(1135), coinWorth(80_001), coinWorth(2_000_000)]).toEqual([2, 20, 2000, 50_000]);
  });
  it("come to rest inside the glass", () => {
    const jar: Jar = { left: 15, right: 249, floor: 235, round: 46, neck: 54, gx: 0, gy: 0.34 };
    const coins: Coin[] = Array.from({ length: 60 }, (_, i) => ({ x: 60 + ((i * 53) % 140), y: -i * 6, px: 60 + ((i * 53) % 140), py: -i * 6, r: 11, a: 0, silver: false }));
    let speed = 0;
    for (let i = 0; i < 900; i++) speed = stepCoins(coins, jar, null);
    expect(speed).toBeLessThan(1);
    expect(coins.every((c) => c.x >= 15 && c.x <= 249 && c.y <= 235)).toBe(true);
  });
});
