import { expect, test, vi } from "vitest";
import { bankTile, lookOf } from "./bank-tile.tsx";

vi.mock("./ui.tsx", () => ({}));
vi.mock("./glyph.tsx", () => ({}));

const same = (names: string[], as: string) => {
  for (const name of names) expect(lookOf(name).mark, name).toBe(lookOf(as).mark);
  expect(lookOf(as).mark).toBeTruthy();
};

test("the branches of a group of banks share its mark", () => {
  same(["Kreissparkasse Köln", "Stadt-Sparkasse Solingen", "SPARKASSE HANAU", "Nord-Ostsee Sparkasse"], "Sparkasse");
  same(["VR Bank Nord", "Berliner Volksbank", "Raiffeisen-Volksbank Aschaffenburg", "Dithmarscher Volks- und Raiffeisenbank"], "Volksbank");
  same(["Raiffeisenbank Aidlingen", "Raiffeisen - meine Bank"], "Raiffeisenbank");
  same(["Sparda-Bank West", "Sparda-Bank München"], "Sparda-Bank");
});
test("a bank is known by the longer name the list of banks gives it", () => {
  same(["ING-DiBa", "ING Bank"], "ING");
  same(["Deutsche Kreditbank Berlin"], "DKB");
  same(["UniCredit Bank - HypoVereinsbank"], "HypoVereinsbank");
  same(["Postbank Ndl der Deutsche Bank"], "Postbank");
  same(["Commerzbank - GF comdirect", "comdirect bank"], "comdirect");
  same(["Commerzbank vormals Dresdner Bank"], "Commerzbank");
  same(["Revolut Bank, Zweigniederlassung Deutschland"], "Revolut");
  same(["N26 Bank"], "N26");
});
test("a longer name is written out, since the lettering would leave the rest away", () => {
  expect(lookOf("Trade Republic").word).toBeTruthy();
  expect(lookOf("Trade Republic Bank").word).toBeUndefined();
});
test("a name that only sounds alike gets no mark", () => {
  for (const name of ["Aachener Bausparkasse", "Volkswagen Bank", "Südtiroler Sparkasse Niederlassung München", "Südtiroler Volksbank", "Landeskreditbank Baden-Württemberg Förderbank", "Ingolstädter Bank", "Meine Bank"]) expect(bankTile(name), name).toBeUndefined();
});
