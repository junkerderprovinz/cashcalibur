import { afterEach, beforeAll, expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
let state: typeof import("./state.ts");
let words: typeof import("./shortfall.ts");
beforeAll(async () => { [state, words] = await Promise.all([import("./state.ts"), import("./shortfall.ts")]); });
afterEach(() => state.forget());

let rev = 0;
/** An account with this much on it, in cents, and the salary coming on the 28th. */
async function fill(balance: number, spent = 0) {
  const reply = {
    rev: ++rev, full: true, gone: [], today: "2026-12-24", currency: "EUR", person: { id: "1", name: "", owner: true }, prefs: {}, ki: {}, accounts: [{ id: "1", name: "Girokonto", bank: null, kind: "giro", balance }],
    bookings: spent ? [{ id: "1", day: "2026-12-05", name: "Markt", amount: -spent, category: null, account: "1" }] : [],
    upcoming: [{ id: "g", day: "2026-12-28", name: "Gehalt", amount: 200000, category: "Einkommen", account: "1" }], categories: [{ name: "Einkommen", kind: "in", art: null, hue: 3, limit: null, subs: [] }],
    banks: [], contracts: [], candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, worth: [], partner: null, locked: false,
  };
  vi.stubGlobal("fetch", async () => Response.json(reply));
  await state.sync();
}
const text = (s: string) => s.replaceAll("\u00a0", " ");

test("money that is missing is not offered for spending", async () => {
  await fill(-20000);
  expect(words.freeLabel()).toBe("Bis zum 28. Dezember fehlen dir");
  expect(words.freeLine()).toBe("Dann kommt dein Gehalt.");
  expect(text(words.outlook())).toBe("fehlen dir am Zahltag etwa 200 €");
  await fill(-30);
  expect(text(words.outlook())).toBe("sind am Zahltag noch etwa 0 € da");
});
test("an empty account and one with money on it name what can be spent", async () => {
  await fill(0);
  expect(words.freeLabel()).toBe("Das kannst du bis 28. Dezember noch ausgeben");
  await fill(40000);
  expect(text(words.freeLine())).toBe("Dann kommt dein Gehalt. Bis dahin sind es 100 € am Tag.");
  expect(text(words.outlook())).toBe("sind am Zahltag noch etwa 400 € da");
});
test("a look ahead says when the money will not last", async () => {
  expect([words.leftLabel(-5, "2026-12-26"), words.leftLabel(-5)]).toEqual(["Am 26. Dezember fehlen dir etwa", "Am Zahltag fehlen dir etwa"]);
  expect([words.leftLabel(5, "2026-12-26"), words.leftLabel(0)]).toEqual(["Am 26. Dezember hast du noch etwa", "Am Zahltag sind noch etwa da"]);
});
