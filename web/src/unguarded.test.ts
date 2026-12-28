import { expect, test, vi } from "vitest";
import { shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
const { withoutFactor } = await import("./unguarded.ts");

test("a restore names those whose second factor stayed behind", () => {
  expect(withoutFactor([])).toBe("");
  expect(withoutFactor([{ name: "Lina", owner: true }, { name: "Mara", owner: false }])).toBe(" Bei dir und Mara ist die Zwei-Faktor-Authentifizierung jetzt aus. Neu einrichten lässt sie sich unter Einstellungen > Sperre.");
});
