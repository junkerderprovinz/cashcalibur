import { afterEach, expect, test, vi } from "vitest";
import { tap } from "./hints.ts";

afterEach(() => vi.unstubAllGlobals());
const pointer = (hovers: boolean) => vi.stubGlobal("matchMedia", (query: string) => ({ matches: query === "(hover: hover)" && hovers }));

test("a hint speaks of clicking with a mouse and of tapping with a finger", () => {
  pointer(true);
  expect(tap()).toBe("Klick");
  pointer(false);
  expect(tap()).toBe("Tipp");
});
