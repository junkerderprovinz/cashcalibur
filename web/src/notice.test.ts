import { beforeAll, expect, test, vi } from "vitest";
import type { Contract } from "./data.ts";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
let notice: typeof import("./notice.ts");
let rhythm: typeof import("./rhythm.ts");
beforeAll(async () => {
  vi.setSystemTime("2026-12-22T12:00");
  [notice, rhythm] = await Promise.all([import("./notice.ts"), import("./rhythm.ts")]);
});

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

test("a debit that is late is expected tomorrow", () => {
  expect(rhythm.nextDebit(contract({ next: "2026-12-31" }))).toBe("2026-12-31");
  expect(rhythm.nextDebit(contract({ next: "2026-12-16" }))).toBe("2026-12-23");
  expect(rhythm.nextDebit(contract({ until: "2026-11" }))).toBeUndefined();
});
