import { expect, test, vi } from "vitest";
import { contents } from "./statement.ts";

vi.mock("./state.ts", () => ({ state: { today: "2026-12-22", currency: "EUR", bookings: [], prefs: {} } }));

test("a statement is announced with its days", () => {
  expect(contents({ count: 24, from: "2026-11-01", to: "2026-12-22", skipped: 0 })).toBe("In der Datei stehen 24 Buchungen vom 1. November 2026 bis zum 22. Dezember 2026.");
  expect(contents({ count: 1, from: "2026-12-03", to: "2026-12-03", skipped: 0 })).toBe("In der Datei steht 1 Buchung vom 3. Dezember 2026.");
});
test("lines nobody can read are not kept quiet", () => {
  const seen = { count: 2, from: "2026-12-03", to: "2026-12-03" };
  expect(contents({ ...seen, skipped: 1 })).toMatch(/Eine Zeile kann ich nicht lesen, sie fehlt dann\.$/);
  expect(contents({ ...seen, skipped: 3 })).toMatch(/3 Zeilen kann ich nicht lesen, sie fehlen dann\.$/);
});
