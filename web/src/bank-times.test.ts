import { expect, test, vi } from "vitest";
import { balanceFrom, fetched, isCut, soon } from "./bank-times.ts";
import type { Account, Bank } from "./data.ts";

vi.mock("./state.ts", () => ({ state: { today: "2026-05-20", currency: "EUR", bookings: [], prefs: {} } }));

const bank = (patch: Partial<Bank>): Bank => ({ name: "Hafenbank", via: "enable", until: null, synced: null, trouble: null, ...patch });
const NOW = new Date(2026, 4, 20, 15, 0).getTime();
const ago = (minutes: number) => bank({ synced: new Date(NOW - minutes * 60_000).toISOString() });

test("an access is only mentioned in its last week", () => {
  expect(soon(bank({ until: null }))).toBeUndefined();
  expect(soon(bank({ until: "2026-05-28" }))).toBeUndefined();
  expect(soon(bank({ until: "2026-05-27" }))).toBe("noch 7 Tage");
  expect(soon(bank({ until: "2026-05-21" }))).toBe("noch 1 Tag");
  expect(soon(bank({ until: "2026-05-20" }))).toBe("nur noch heute");
  expect(soon(bank({ until: "2026-05-19" }))).toBe("abgelaufen");
});
test("the last fetch gets vaguer the longer ago it was", () => {
  expect(fetched(bank({}), NOW)).toBe("noch nie");
  expect(fetched(ago(1), NOW)).toBe("gerade eben");
  expect(fetched(ago(15), NOW)).toBe("vor 15 Minuten");
  expect(fetched(ago(180), NOW)).toBe("heute, 12:00");
  expect(fetched(ago(24 * 60), NOW)).toBe("gestern, 15:00");
  expect(fetched(ago(5 * 24 * 60), NOW)).toMatch(/^am 15\. /);
});
test("a balance the bank has brought is never said to be typed in", () => {
  const account = (bank: string | null) => ({ id: "1", name: "Giro", bank }) as Account;
  expect(balanceFrom(account("Hafenbank"), bank({}))).toBe("abgerufen noch nie");
  expect(balanceFrom(account("Hafenbank"))).toBe("nicht mehr verbunden");
  expect(balanceFrom(account(null))).toBe("von dir eingetragen");
});
test("a bank is cut off once only the user can help", () => {
  expect(isCut(bank({ trouble: "access_missing" }))).toBe(true);
  expect(isCut(bank({ trouble: "service_busy" }))).toBe(false);
  expect(isCut(bank({}))).toBe(false);
});
