import { expect, test, vi } from "vitest";
import { answer, booking } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { state, sync } = await import("./state.ts");
const { canFeed, isLoose, standing } = await import("./standing.ts");
const { done, goalLine, inside, isOwner, ownTarget, savers, unplanned } = await import("./goal-end.ts");
const { whatGoes } = await import("./leaving.ts");

const person = (id: string, name: string) => ({ id, name, owner: id === "1", joined: true });
const account = (id: string, holder: string, more = {}) => ({ id, holder, name: `Konto ${id}`, bank: null, balance: 100000, kind: "sparen", ...more });
/** Sums are in cents, as the server sends them. */
const common = (parts: number[], more = {}) => ({
  id: "4", name: "Sofa", art: "sofa", target: 100000, saved: parts[0], monthly: 0, account: "1",
  joint: { owner: "1", people: parts.map((saved, i) => ({ person: String(i + 1), saved })), end: "2027-05" }, ...more,
});
async function shown(goals: unknown[], more = {}) {
  vi.stubGlobal("fetch", async () => Response.json(answer({ accounts: [account("1", "1"), account("2", "2", { meant: 30000 })], people: [person("1", "Lina"), person("2", "Mara")], goals, ...more })));
  await sync();
  return state.goals[0];
}

test("a common goal is as far as everybody together has brought it", async () => {
  const g = await shown([common([20000, 35050])]);
  expect([inside(g), done(g), goalLine(g)]).toEqual([550.5, false, "Zu zweit, fertig im Mai 2027"]);
  const reached = await shown([common([20000, 70000, 10000])]);
  expect([done(reached), goalLine(reached)]).toEqual([true, "Zu dritt, geschafft"]);
  expect(goalLine(await shown([common([0, 0], { joint: { owner: "2", people: Array.from({ length: 8 }, (_, i) => ({ person: String(i), saved: 0 })), end: null } })]))).toBe("Zu 8, noch offen");
});

test("only ones own part counts for the free money and the sum of all goals", async () => {
  const g = await shown([common([20000, 35000]), { ...common([5000]), id: "5", joint: undefined }]);
  expect(unplanned("1")).toBe(750);
  expect(ownTarget(g)).toBe(650);
  expect(ownTarget(await shown([common([20000, 90000])]))).toBe(200);
});

test("what others have put aside on a shared account is not free either", async () => {
  await shown([]);
  expect(unplanned("2")).toBe(700);
});

test("whoever shares a goal decides on it", async () => {
  const g = await shown([common([0, 0])]);
  expect([isOwner(g), savers(g)]).toEqual([true, ["2"]]);
  const other = await shown([common([0, 0], { joint: { owner: "2", people: [{ person: "2", saved: 0 }, { person: "1", saved: 0 }], end: null } })]);
  expect([isOwner(other), savers(other)]).toEqual([false, ["2"]]);
});

test("a booking adds to a common goal only for whoever pays it", async () => {
  const rates = (from: string) => ["2026-09", "2026-10", "2026-11"].map((m) => ({ ...booking(m, "Rate"), day: `${m}-03`, account: from, amount: -5000, route: [from, "1"] }));
  const bookings = [...rates("2"), ...rates("1").map((b) => ({ ...b, id: `${b.id}x`, name: "Eigene", route: ["1", "2"] }))];
  const fits = (g: Parameters<typeof canFeed>[1]) => standing().filter((s) => canFeed(s, g)).map((s) => s.name);
  expect(fits(await shown([common([20000, 0])], { bookings }))).toEqual([]);
  const plain = { ...common([20000]), joint: undefined };
  expect(fits(await shown([plain], { bookings }))).toEqual(["Rate"]);
  const loose = await shown([common([0, 0], { account: null })], { bookings });
  expect([isLoose(loose), fits(loose)]).toEqual([true, ["Eigene"]]);
});

test("a common goal stays when the account of a part goes", async () => {
  await shown([common([20000, 0])]);
  expect(whatGoes(state.accounts[0], null)).toBe("Auf diesem Konto gibt es keine Buchungen.");
});
