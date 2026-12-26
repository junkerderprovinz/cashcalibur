import { expect, test, vi } from "vitest";
import type { Goal } from "./data.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { goalEnd, goalLine, onceReached } = await import("./goal-end.ts");
const { thisMonth } = await import("./calendar.ts");
const { monthAfter } = await import("./rhythm.ts");
const house = (monthly: number): Goal => ({ id: "1", name: "Haus", art: "haus", target: 100_000, saved: 0, monthly, account: "1" });

test("names the month a goal is reached in", () => {
  expect(goalEnd(house(1000))).toBe(monthAfter(thisMonth(), 100));
  expect(goalLine(house(1000))).toMatch(/^fertig im /);
});

test("says so when a goal lies more than a hundred years away", () => {
  expect(goalEnd(house(1))).toBeNull();
  expect(goalLine(house(1))).toBe("fertig in über 100 Jahren");
  expect(goalLine(house(0))).toBe("ohne festen Betrag im Monat");
});

test("a goal is new to have been reached once, and never if it was before", () => {
  let reached = false;
  const isNew = onceReached(() => reached);
  expect(isNew()).toBe(false);
  reached = true;
  expect([isNew(), isNew()]).toEqual([true, false]);
  expect(onceReached(() => reached)()).toBe(false);
});
