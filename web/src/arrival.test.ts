import { expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.stubGlobal("document", { hidden: false, addEventListener: () => {}, removeEventListener: () => {} });
const { arrived, hints } = await import("./arrival.ts");

const HERE = [{ id: "a", name: "Giro" }];

test("says where the bookings of a file without an account name go", () => {
  expect(hints({ accounts: [{ name: "", account: "a" }], undated: 0 }, HERE)).toBe("In der Datei steht kein Kontoname. Die Buchungen kommen zu „Giro“.");
  expect(hints({ accounts: [{ name: "", account: null }], undated: 0 }, HERE)).toBe("In der Datei steht kein Kontoname. Für die Buchungen entsteht ein neues Konto.");
  expect(hints({ accounts: [{ name: "Sparbuch", account: null }], undated: 0 }, HERE)).toBe("");
});

test("counts the lines without a day", () => {
  expect(hints({ accounts: [], undated: 1 }, HERE)).toBe("Eine Zeile bleibt weg, weil ich ihr Datum nicht lesen kann.");
  expect(hints({ accounts: [], undated: 3 }, HERE)).toBe("3 Zeilen bleiben weg, weil ich ihr Datum nicht lesen kann.");
});

test("names new accounts where no booking came with them", () => {
  const [here, fresh] = [{ name: "Giro", account: "a" }, { name: "Sparbuch", account: null }];
  expect(arrived(2, [here, fresh], "YNAB")).toBe("2 Buchungen aus YNAB sind jetzt hier.");
  expect(arrived(1, [here], "YNAB")).toBe("1 Buchung aus YNAB ist jetzt hier.");
  expect(arrived(0, [here, fresh], "YNAB")).toBe("1 Konto aus YNAB ist jetzt hier.");
  expect(arrived(0, [here], "YNAB")).toBe("Es war schon alles da.");
});
