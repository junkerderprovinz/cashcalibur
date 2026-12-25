import { afterEach, beforeAll, expect, test, vi } from "vitest";
import type { Contract } from "./data.ts";
import { answer } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
let notice: typeof import("./notice.ts");
let rhythm: typeof import("./rhythm.ts");
let state: typeof import("./state.ts");
beforeAll(async () => {
  vi.setSystemTime("2026-12-22T12:00");
  [notice, rhythm, state] = await Promise.all([import("./notice.ts"), import("./rhythm.ts"), import("./state.ts")]);
});
afterEach(() => on("2026-12-22"));

/** Lets the server say what day it is. */
async function on(today: string) {
  vi.stubGlobal("fetch", async () => Response.json(answer({ today })));
  await state.sync();
}

const contract = (more: Partial<Contract>): Contract => ({ name: "Strom", amount: 84, day: 31, category: null, from: "2025-01", notice: "", remind: false, ...more });

test.each([
  ["1 Monat zum Jahresende", { by: "2027-11-30", end: "2027-12-31" }],
  ["Zum Jahresende", { by: "2026-12-31", end: "2026-12-31" }],
  ["1 Monat zum 15. März", { by: "2027-02-15", end: "2027-03-15" }],
  ["Zum 15. März", { by: "2027-03-15", end: "2027-03-15" }],
  ["3 Monate zum 31. Mai", { by: "2027-02-28", end: "2027-05-31" }],
  ["1 Monat zum 30. Juni", { by: "2027-05-31", end: "2027-06-30" }],
  ["Jederzeit", { end: "2026-12-22", often: true }],
  ["Zum Monatsende", { by: "2026-12-31", end: "2026-12-31", often: true }],
  ["Bis zum 10. des Vormonats", { by: "2027-01-10", end: "2027-01-31", often: true }],
  ["1 Monat, jederzeit", { end: "2027-01-22", often: true }],
  ["Endet mit der letzten Rate", null],
  ["", {}],
])("the notice %j leads to its next chance", (text, way) => {
  expect(notice.wayOut({ notice: text })).toEqual(way);
});

test.each([
  [0, "any", "Jederzeit"], [2, "any", "2 Monate, jederzeit"], [1, "month", "1 Monat zum Monatsende"], [0, "month", "Zum Monatsende"],
  [3, "year", "3 Monate zum Jahresende"], [1, "03-15", "1 Monat zum 15. März"], [0, "12-01", "Zum 1. Dezember"],
])("a period of %i months to %j is written down and read again", (months, end, text) => {
  expect(notice.spellNotice({ months, end })).toBe(text);
  expect(notice.readNotice(text)).toEqual({ months, end });
});

test("a notice of another kind is left to the user", () => {
  expect(notice.readNotice("Bis zum 10. des Vormonats")).toBeUndefined();
  expect(notice.readNotice("")).toBeUndefined();
});

test("a day moved by months stays inside a shorter month", () => {
  expect(notice.shift("2027-03-31", "1m", -1)).toBe("2027-02-28");
  expect(notice.shift("2026-12-31", "2m", 1)).toBe("2027-02-28");
  expect(notice.shift("2027-01-05", "7", -1)).toBe("2026-12-29");
});

test("the next debit keeps the rhythm of the contract", () => {
  expect(rhythm.nextDebit(contract({}))).toBe("2026-12-31");
  expect(rhythm.nextDebit(contract({ day: 22 }))).toBe("2027-01-22");
  expect(rhythm.nextDebit(contract({ from: "2025-02", every: 3 }))).toBe("2027-02-28");
  expect(rhythm.nextDebit(contract({ from: "2025-11", every: 24, day: 5 }))).toBe("2027-11-05");
});

test("a contract that has taken its last debit has no next one", () => {
  expect(rhythm.nextDebit(contract({ until: "2026-11" }))).toBeUndefined();
  expect(rhythm.nextDebit(contract({ day: 5, until: "2026-12" }))).toBeUndefined();
  expect(rhythm.nextDebit(contract({ until: "2026-12" }))).toBe("2026-12-31");
});

test.each([
  ["2026-12-25", "12 Monate, jederzeit", "2027-12-25"],
  ["2027-07-01", "6 Monate, jederzeit", "2028-01-01"],
  ["2027-01-31", "1 Monat, jederzeit", "2027-02-28"],
])("cancelled on %s, a notice of %j ends on %s", async (today, text, end) => {
  await on(today);
  expect(notice.wayOut({ notice: text })).toEqual({ end, often: true });
});

test("the last month of a contract follows from its notice period alone", () => {
  expect(["", "Siehe Vertrag"].map((text) => notice.lastMonth({ notice: text }))).toEqual([undefined, undefined]);
  expect(notice.lastMonth({ notice: "Jederzeit" })).toBe("2026-12");
  expect(notice.lastMonth({ notice: "3 Monate zum Jahresende" })).toBe("2027-12");
});

test("a reminder has gone out once its day is over", () => {
  const reminder = (more: Partial<Contract>) => notice.reminderOf(contract(more));
  expect(reminder({ notice: "1 Monat zum 10. Februar", remindIn: "1m", remindFrom: "2026-11-01" })).toMatchObject({ by: "2027-01-10", day: "2026-12-10", sent: true });
  expect(reminder({ notice: "1 Monat zum 10. Februar", remindIn: "1m", remindFrom: "2026-12-22" })).toMatchObject({ day: "2026-12-10", sent: false });
  expect(reminder({ notice: "Jederzeit", remindIn: "3m", remindFrom: "2026-09-22" })).toMatchObject({ day: "2026-12-22", sent: false });
  expect(reminder({ notice: "Jederzeit", remindIn: "3m", remindFrom: "2026-01-01" })).toMatchObject({ day: "2026-04-01", sent: true });
});

test("a reminder picked for a deadline comes after three months once there is none", () => {
  expect(notice.reminderOf(contract({ notice: "Jederzeit", remindIn: "2m", remindFrom: "2026-12-01" }))).toMatchObject({ at: "3m", day: "2027-03-01" });
});
