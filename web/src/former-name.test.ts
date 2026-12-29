import { expect, test, vi } from "vitest";

type Shelf = Record<string, string>;

test("a device keeps its look and lock under the new name", async () => {
  const kept = { "coinrealm-look": "dunkel", "coinrealm-lock": "true", "cashcalibur-lock": "false", other: "1" };
  const shelf = Object.create({
    getItem(this: Shelf, key: string) { return this[key] ?? null; },
    setItem(this: Shelf, key: string, value: string) { this[key] = value; },
    removeItem(this: Shelf, key: string) { delete this[key]; },
  });
  vi.stubGlobal("localStorage", Object.assign(shelf, kept));
  await import("./former-name.ts");
  expect({ ...shelf }).toEqual({ "cashcalibur-look": "dunkel", "cashcalibur-lock": "false", other: "1" });
});
