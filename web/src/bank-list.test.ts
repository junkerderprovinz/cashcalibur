import { expect, test } from "vitest";
import { countriesIn, fileOnly, findBanks, type Listed } from "./bank-list.ts";

const bank = (name: string, country: string): Listed => ({ name, country, personal: true, business: false, connected: null });
const LIST = [bank("Banque du Port", "FR"), bank("Volksbank Beispielland", "DE"), bank("Volksbank Wien", "AT"), bank("Hafenbank", "DE"), bank("Scalable Capital", "DE")];
const names = (find: string) => findBanks(LIST, find, "DE").map((b) => b.name);

test("banks of the home country come first", () => expect(names("volksbank")).toEqual(["Volksbank Beispielland", "Volksbank Wien"]));
test("every word has to be in the name, in any order", () => expect(names("land volks")).toEqual(["Volksbank Beispielland"]));
test("a name that begins with the search stands before one that only holds it", () => expect(findBanks([bank("Hafenbank", "DE"), bank("Bank am Markt", "DE")], "bank", "DE")[0].name).toBe("Bank am Markt"));
test("a bank without a way in is only offered as a file", () => {
  expect(names("scal")).toEqual([]);
  expect(fileOnly("scal")).toEqual(["Scalable Capital"]);
});

const MANY = Array.from({ length: 300 }, (_, i) => bank(`Raiffeisenbank ${i}`, "DE"));
test("every bank is listed, however many there are", () => expect(findBanks([...MANY, bank("Zypernbank", "CY")], "", "DE").at(-1)!.name).toBe("Zypernbank"));
test("a bank with exactly the name that was typed comes first from any country", () => expect(findBanks([...MANY, bank("Raiffeisen", "AT")], "raiffeisen ", "DE")[0].country).toBe("AT"));
test("a picked country leaves only its banks", () => expect(findBanks(LIST, "", "DE", "AT").map((b) => b.name)).toEqual(["Volksbank Wien"]));
test("the countries stand in the order of their names", () => expect(countriesIn(LIST)).toEqual([{ code: "DE", name: "Deutschland" }, { code: "FR", name: "Frankreich" }, { code: "AT", name: "Österreich" }]));
