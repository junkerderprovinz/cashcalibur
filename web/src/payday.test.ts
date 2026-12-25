import { beforeAll, describe, expect, test, vi } from "vitest";
import { answer, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
let state: typeof import("./state.ts");
let store: typeof import("./store.ts");
let rhythm: typeof import("./rhythm.ts");
let ahead: typeof import("./forecast.ts").ahead;
beforeAll(async () => {
  [state, store, rhythm, { ahead }] = await Promise.all([import("./state.ts"), import("./store.ts"), import("./rhythm.ts"), import("./forecast.ts")]);
});

let rev = 0;
/** Fills the page the way the server does, in cents. */
async function fill(more: object) {
  const accounts = [{ id: "1", name: "Giro", kind: "giro", connected: false, balance: 200000 }];
  const categories = [{ id: "1", name: "Einkommen", kind: "in", subs: [] }, { id: "2", name: "Freizeit", subs: [] }];
  vi.stubGlobal("fetch", async () => Response.json(answer({ rev: ++rev, today: "2026-12-22", accounts, categories, ...more })));
  await state.sync();
}
const salary = (due: string, more = {}) => ({ day: due, due, name: "Muster GmbH", amount: 294000, category: "Einkommen", account: "1", ...more });
const debit = (name: string, due: string, amount: number, more = {}) => ({ day: due, due, name, amount: -amount, category: null, contract: name, account: "1", ...more });
const contract = (name: string, next: string | undefined, amount: number, more = {}) =>
  ({ id: name, name, amount, day: Number(next?.slice(8) ?? 1), category: null, from: "2026-01", every: 1, reserve: false, notice: "", remind: false, next, account: "1", ...more });
const booking = (day: string, name: string, amount: number, more = {}) => ({ id: `${day}${name}`, day, name, amount, category: "Freizeit", account: "1", ...more });

test("the day of a loan is named once it was debited", async () => {
  const [car, rent] = [debit("Autokredit", "2027-01-01", 20000), debit("Miete", "2027-01-01", 89000)];
  const loan = { id: "1", name: "Autokredit", art: "auto", sum: 1200000, rate: 0, pay: 20000, from: "2027-01", extras: [] };
  const known = (account?: string) => fill({ loans: [loan], contracts: [contract("Autokredit", "2027-01-01", 20000, { account }), contract("Miete", "2027-01-01", 89000)] });
  await known();
  expect([car, rent].map(store.dayOf)).toEqual(["Januar 2027", "1. Januar"]);
  await known("1");
  expect(store.dayOf(car)).toBe("1. Januar");
});

describe("the free money", () => {
  /** The debits and savings the window lists, which have to lead from the balance to what is left. */
  const lines = () => {
    const f = store.free();
    const taken = [...f.debits.map((u) => [u.name, u.amount]), ...f.reserves.map((c) => [c.name, -c.saved!])] as [string, number][];
    expect(f.balance + taken.reduce((sum, [, amount]) => sum + amount, 0)).toBeCloseTo(f.left, 5);
    return taken;
  };

  test("counts the last day of the month while no salary is known", async () => {
    await fill({ upcoming: [debit("Strom", "2026-12-30", 5000), debit("Miete", "2026-12-31", 80000)] });
    expect(lines()).toEqual([["Strom", -50], ["Miete", -800]]);
    expect(store.free().left).toBe(1150);
  });
  test("leaves a debit on payday to the salary, but not one that is late", async () => {
    await fill({ upcoming: [salary("2026-12-23"), debit("Kita", "2026-12-20", 30000, { day: "2026-12-23" }), debit("Miete", "2026-12-23", 80000)] });
    expect(lines()).toEqual([["Kita", -300]]);
  });
  test("is that of the account the salary arrives on", async () => {
    const accounts = [{ id: "1", name: "Alt", kind: "giro", balance: 5000 }, { id: "2", name: "Gehaltskonto", kind: "giro", balance: 100000 }];
    await fill({
      accounts,
      upcoming: [debit("Kita", "2026-12-24", 30000), debit("Verein", "2026-12-24", 1000, { account: null }), debit("Strom", "2026-12-24", 5000, { account: "2" }), salary("2026-12-30", { account: "2" })],
      contracts: [contract("Kfz", "2027-06-05", 120000, { every: 12, reserve: true, saved: 60000 }), contract("Steuer", "2027-06-05", 120000, { every: 12, reserve: true, saved: 20000, account: "2" })],
    });
    expect(store.free().from).toBe("Gehaltskonto");
    expect(lines()).toEqual([["Verein", -10], ["Strom", -50], ["Steuer", -200]]);
  });
  test("is my own before that of an account somebody shares with me", async () => {
    const theirs = { id: "1", holder: "2", name: "Ihr Giro", kind: "giro", balance: 5000 };
    const mine = { id: "2", holder: "1", name: "Sparbuch", kind: "sparen", sort: "sparbuch", balance: 100000 };
    await fill({ accounts: [theirs, mine] });
    expect(store.free().from).toBe("Sparbuch");
    await fill({ accounts: [theirs, mine], upcoming: [salary("2026-12-27")] });
    expect(store.free().from).toBe("Ihr Giro");
  });
  test("does not come from a wallet, not even from an empty one", async () => {
    await fill({ accounts: [{ id: "1", name: "Wallet", kind: "krypto", balance: 0 }, { id: "2", name: "Geldbeutel", kind: "bar", balance: 4000 }] });
    expect(store.free().from).toBe("Geldbeutel");
  });
  test("never comes from an account that does not pay for the everyday, not even with a salary on it", async () => {
    const never = ["kreditkarte", "kinder", "kaution", "festgeld", "bausparen", "vl", "rente", "leben", "verliehen", "depot"].map((sort, i) => ({ id: String(i + 10), name: sort, sort, kind: sort === "depot" ? "depot" : ["kreditkarte", "kinder"].includes(sort) ? "giro" : "sparen", balance: 100 }));
    await fill({ accounts: never, upcoming: [salary("2026-12-30", { account: "10" })] });
    expect(store.free().from).toBeUndefined();
    const better = [["Zinsen", "sparen", "tagesgeld"], ["Firma", "giro", "geschaeft"], ["Haushalt", "giro", "gemeinschaft"]].map(([name, kind, sort], i) => ({ id: String(i + 30), name, kind, sort, balance: 100 }));
    for (const n of [1, 2, 3]) {
      await fill({ accounts: [...never, ...better.slice(0, n)] });
      expect(store.free().from).toBe(better[n - 1].name);
    }
  });
  test("takes a contract that is due whole and not a second time", async () => {
    const yearly = contract("Kfz", "2026-12-28", 120000, { every: 12, reserve: true, saved: 110000 });
    await fill({ upcoming: [debit("Kfz", "2026-12-28", 120000)], contracts: [yearly] });
    expect(lines()).toEqual([["Kfz", -1200]]);
  });
});

describe("the forecast", () => {
  const on = (id: string) => ahead(state.state.accounts.find((a) => a.id === id)!);
  const events = (id = "1") => on(id).flatMap(({ day, list }) => list.map((e) => `${day} ${e.name} ${e.amount}`));

  test("expects a late debit once tomorrow and then on its day", async () => {
    await fill({ contracts: [contract("Kita", "2026-12-16", 30000)] });
    expect(events()).toEqual(["2026-12-23 Kita -300", "2027-01-16 Kita -300", "2027-02-16 Kita -300", "2027-03-16 Kita -300"]);
  });
  test("does not repeat a debit that came early", async () => {
    await fill({ contracts: [contract("Miete", "2027-02-01", 89000)] });
    expect(events()).toEqual(["2027-02-01 Miete -890", "2027-03-01 Miete -890"]);
  });
  test("ends with the last month of a contract and keeps the last day of a short one", async () => {
    await fill({ contracts: [contract("Strom", "2026-12-31", 5000, { until: "2027-02" }), contract("Handy", undefined, 1500)] });
    expect(events()).toEqual(["2026-12-31 Strom -50", "2027-01-31 Strom -50", "2027-02-28 Strom -50"]);
  });
  test("goes on in the account that is left when the old one was archived", async () => {
    await fill({
      accounts: [{ id: "1", name: "Alt", kind: "giro", balance: 0, archived: true }, { id: "2", name: "Neu", kind: "giro", balance: 100000 }],
      upcoming: [debit("Miete", "2026-12-28", 89000), salary("2026-12-30")],
      contracts: [contract("Miete", "2026-12-28", 89000)],
    });
    expect(events("2").slice(0, 2)).toEqual(["2026-12-28 Miete -890", "2026-12-30 Muster GmbH 2940"]);
    expect(store.free().left).toBe(110);
  });
  test("spreads what is usual on an account over its own months", async () => {
    const old = [4, 5, 6, 7, 8, 9].map((month) => booking(`2026-0${month}-02`, "Laden", -1000));
    const accounts = [{ id: "1", name: "Alt", kind: "giro", balance: 0 }, { id: "2", name: "Neu", kind: "giro", balance: 100000 }];
    await fill({ accounts, bookings: [booking("2026-11-20", "Laden", -30000, { account: "2" }), booking("2026-11-02", "Laden", -30000, { account: "2" }), ...old.reverse()] });
    expect(on("2")[30].v).toBeCloseTo(1000 - 600);
  });
  test("counts a transfer that is a contract once", async () => {
    const save = (day: string) => booking(day, "Bausparer", -10000, { contract: "Bausparer", route: ["1", "2"], category: "Umbuchung" });
    await fill({ bookings: [save("2026-11-20"), save("2026-10-20"), save("2026-09-02")], contracts: [contract("Bausparer", "2027-01-20", 10000)] });
    expect(events()).toEqual(["2027-01-20 Bausparer -100", "2027-02-20 Bausparer -100", "2027-03-20 Bausparer -100"]);
  });
});

test.each([
  ["monthly", 1, ["2026-11-30", "2026-11-02", "2026-09-30", "2026-08-31"]],
  ["monthly", 1, ["2026-12-01", "2026-10-30", "2026-10-01"]],
  ["every quarter", 3, ["2026-12-01", "2026-09-01"]],
  ["yearly", 12, ["2026-12-01", "2026-11-30", "2025-12-02"]],
])("debits that come %s are recognised by their distance", (_, every, days) => {
  expect(rhythm.foundRhythm(days)?.[0]).toBe(every);
});

test("a single debit or two of one day have no rhythm", () => {
  expect([[], ["2026-12-01"], ["2026-12-01", "2026-12-01"]].map((days) => rhythm.foundRhythm(days))).toEqual([undefined, undefined, undefined]);
});
