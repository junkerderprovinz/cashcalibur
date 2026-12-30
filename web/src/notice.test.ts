import cases from "../../server/src/notice-cases.json";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { Contract } from "./data.ts";
import { answer } from "./fake-state.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.setSystemTime("2026-12-22T12:00");
const notice = await import("./notice.ts");
const rhythm = await import("./rhythm.ts");
const state = await import("./state.ts");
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
  ["365 Tage zum Jahresende", { by: "2026-12-31", end: "2027-12-31" }],
  ["1200 Monate zum Monatsende", { by: "2026-12-31", end: "2126-12-31", often: true }],
  ["1201 Monate zum Monatsende", {}],
  ["99999 Tage zum Jahresende", {}],
  ["5201 Wochen, jederzeit", {}],
  ["Endet mit der letzten Rate", null],
  ["", {}],
])("the notice %j leads to its next chance", (text, way) => {
  expect(notice.wayOut({ notice: text })).toEqual(way);
});

test.each([
  ["0m", "any", "Jederzeit"], ["2m", "any", "2 Monate, jederzeit"], ["1m", "month", "1 Monat zum Monatsende"], ["0m", "month", "Zum Monatsende"],
  ["3m", "year", "3 Monate zum Jahresende"], ["1m", "03-15", "1 Monat zum 15. März"], ["0m", "12-01", "Zum 1. Dezember"],
  ["6w", "year", "6 Wochen zum Jahresende"], ["1w", "any", "1 Woche, jederzeit"], ["14d", "03-15", "14 Tage zum 15. März"], ["1d", "month", "1 Tag zum Monatsende"],
])("a period of %j to %j is written down and read again", (ahead, end, text) => {
  expect(notice.spellNotice({ ahead, end })).toBe(text);
  expect(notice.readNotice(text)).toEqual({ ahead, end });
});

test("a notice of another kind is left to the user", () => {
  expect(notice.readNotice("Bis zum 10. des Vormonats")).toBeUndefined();
  expect(notice.readNotice("")).toBeUndefined();
  expect(notice.readNotice("1201 Monate zum Monatsende")).toBeUndefined();
});

test("a day moved by months stays inside a shorter month", () => {
  expect(notice.shift("2027-03-31", "1m", -1)).toBe("2027-02-28");
  expect(notice.shift("2026-12-31", "2m", 1)).toBe("2027-02-28");
  expect(notice.shift("2027-01-05", "7", -1)).toBe("2026-12-29");
  expect(notice.shift("2027-01-05", "2w", -1)).toBe("2026-12-22");
  expect(notice.shift("2026-12-30", "3d", 1)).toBe("2027-01-02");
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

test("a reminder comes after a time of the user's own", () => {
  expect(notice.reminderOf(contract({ notice: "1 Monat zum 10. Februar", remindIn: "-3w", remindFrom: "2026-12-01" }))).toMatchObject({ at: "-3w", day: "2026-12-20" });
  expect(notice.reminderOf(contract({ notice: "Jederzeit", remindIn: "+5m", remindFrom: "2026-12-01" }))).toMatchObject({ at: "+5m", day: "2027-05-01" });
});
test("a time of the user's own for a deadline does not count once there is none", () => {
  expect(notice.reminderOf(contract({ notice: "Jederzeit", remindIn: "-3w", remindFrom: "2026-12-01" }))).toMatchObject({ at: "3m", day: "2027-03-01" });
  expect(notice.reminderOf(contract({ notice: "1 Monat zum 10. Februar", remindIn: "+5m", remindFrom: "2026-12-01" }))).toMatchObject({ at: "1m", day: "2026-12-10" });
});

test("a debit can come after any number of months", () => {
  expect(rhythm.rhythmOf(contract({ every: 4 }))).toEqual([4, "Alle 4 Monate", "alle 4 Monate"]);
  expect(rhythm.rhythmOf(contract({ every: 36 }))).toEqual([36, "Alle 3 Jahre", "alle 3 Jahre"]);
  expect(rhythm.rhythmOf(contract({}))[1]).toBe("Jeden Monat");
});

test("a reminder picked for a deadline comes after three months once there is none", () => {
  expect(notice.reminderOf(contract({ notice: "Jederzeit", remindIn: "2m", remindFrom: "2026-12-01" }))).toMatchObject({ at: "3m", day: "2027-03-01" });
});

describe("in English", () => {
  async function speaking() {
    vi.resetModules();
    vi.stubGlobal("localStorage", { getItem: () => "en", setItem: () => {} });
    vi.stubGlobal("fetch", async () => Response.json(answer({ today: "2026-12-22" })));
    await (await import("./state.ts")).sync();
    return import("./notice.ts");
  }
  test.each([
    ["3 Monate zum Jahresende", "3 months to the end of the year"], ["6 Wochen zum 15. März", "6 weeks to 15 March"], ["1 Tag zum Monatsende", "1 day to the end of the month"],
    ["1 Monat, jederzeit", "1 month, at any time"], ["Jederzeit", "At any time"], ["Zum 1. Dezember", "To 1 December"],
  ])("the stored notice %j reads %j", async (stored, shown) => {
    expect((await speaking()).sayNotice(stored)).toBe(shown);
  });
  test.each(["", "Siehe Vertrag", "Bis zum 10. des Vormonats", "3 Monate zum Jahresende, nur per Brief"])("a notice that holds something else stays as it is: %j", async (text) => {
    expect((await speaking()).sayNotice(text)).toBe(text);
  });
  test("a picked notice is still stored in German", async () => {
    const { spellNotice, spellPeriod } = await speaking();
    expect(spellNotice({ ahead: "6w", end: "03-15" })).toBe("6 Wochen zum 15. März");
    expect(spellPeriod("6w")).toBe("6 weeks");
  });
  test("the notice after a minimum term is in English too", async () => {
    const { noticeOf } = await speaking();
    expect(noticeOf({ ...year, notice: "3 Monate zum 15. März" })).toBe("3 months, then to 15 March");
    expect(noticeOf({ ...year, notice: "Zum Jahresende" })).toBe("Then to the end of the year");
    expect(noticeOf({ notice: "1 Monat, jederzeit" })).toBe("1 month, at any time");
  });
});
