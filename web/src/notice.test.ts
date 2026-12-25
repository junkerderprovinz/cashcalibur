import cases from "../../server/src/notice-cases.json";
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

test.each(cases as (Partial<Contract> & { case: string; today: string; notice: string; by?: string; end?: string })[])("$case", async (c) => {
  await on(c.today);
  const { by, end, often } = notice.wayOut(c) ?? {};
  expect({ by: often ? undefined : by, end }).toEqual({ by: c.by, end: c.end });
});

const year = { notice: "1 Monat, jederzeit", start: "2026-03-15", term: 12 };
test("a contract cancelled to the end of its minimum term keeps that end", async () => {
  await on("2027-02-20");
  expect(notice.wayOut({ ...year, until: "2027-03" })).toEqual({ by: "2027-02-14", end: "2027-03-14" });
  expect(notice.lastMonth(year)).toBe("2027-03");
  expect(notice.wayOut({ ...year, notice: "Endet mit der letzten Rate" })).toBeNull();
});

test("the notice is for the time after a minimum term that still runs", async () => {
  const said = (more: Partial<Contract>) => notice.noticeOf(contract({ ...year, ...more }));
  expect(said({})).toBe("1 Monat, danach jederzeit");
  expect(said({ notice: "Zum Jahresende" })).toBe("Danach zum Jahresende");
  expect(said({ notice: "3 Monate zum 15. März" })).toBe("3 Monate, danach zum 15. März");
  expect(said({ notice: "" })).toBe("");
  expect(said({ start: "2024-03-15" })).toBe("1 Monat, jederzeit");
});

test("a reminder for the end of the minimum term is over with its last day to cancel", async () => {
  const reminder = (more: Partial<Contract>) => notice.reminderOf(contract({ ...year, remindIn: "1m", remindFrom: "2026-05-01", ...more }));
  expect(reminder({})).toMatchObject({ by: "2027-02-14", day: "2027-01-14", sent: false });
  await on("2027-02-15");
  expect(reminder({})).toMatchObject({ by: undefined, at: "1m", day: "2027-01-14", sent: true });
  expect(reminder({ remindFrom: "2027-02-15" })).toMatchObject({ day: "2027-03-15", sent: false });
});

test("a debit that is late is expected tomorrow", () => {
  expect(rhythm.nextDebit(contract({ next: "2026-12-31" }))).toBe("2026-12-31");
  expect(rhythm.nextDebit(contract({ next: "2026-12-16" }))).toBe("2026-12-23");
  expect(rhythm.nextDebit(contract({ until: "2026-11" }))).toBeUndefined();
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
