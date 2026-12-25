import { beforeAll, describe, expect, it, vi } from "vitest";
import type { Item, Reading } from "./receipt-parts.ts";

vi.stubGlobal("localStorage", { getItem: () => null });
let othersOn: typeof import("./receipt-parts.ts").othersOn;
let partsOf: typeof import("./receipt-parts.ts").partsOf;
let whyWhole: typeof import("./receipt-parts.ts").whyWhole;
beforeAll(async () => { ({ othersOn, partsOf, whyWhole } = await import("./receipt-parts.ts")); });

const care = { category: "Gesundheit & Pflege", sub: "Drogerie" };
const item = (name: string, amount: number, place: Item["place"] = null): Item => ({ name, amount, place });
const reading = (items: Item[], patch: Partial<Reading> = {}): Reading => ({ total: items.reduce((s, i) => s + i.amount, 0), day: null, shop: null, place: null, items, complete: true, ...patch });
const known = ["Lebensmittel", "Gesundheit & Pflege"];
const booking = { amount: -12.95, category: "Lebensmittel" };

describe("items of another category", () => {
  const items = [item("Brot", 800, { category: "Lebensmittel" }), item("Shampoo", 495, care)];
  it("are found on a receipt that fits the booking", () => {
    expect(othersOn(reading(items), booking, known).map((i) => i.name)).toEqual(["Shampoo"]);
  });
  it("are left alone when the receipt was read in part or shows another sum", () => {
    expect(othersOn(reading(items, { complete: false }), booking, known)).toEqual([]);
    expect(othersOn(reading(items), { ...booking, amount: -13 }, known)).toEqual([]);
  });
  it("are left alone when nothing would remain for the booking itself", () => {
    expect(othersOn(reading([item("Shampoo", 1295, care)]), booking, known)).toEqual([]);
  });
  it("need a category that is there", () => {
    expect(othersOn(reading(items), booking, ["Lebensmittel"])).toEqual([]);
  });
});

describe("a receipt with nothing to split", () => {
  const bread = item("Brot", 800, { category: "Lebensmittel" });
  const why = (r: Reading, amount = -12.95) => whyWhole(r, { ...booking, amount }, known).replaceAll("\u00a0", " ");
  it("says that it shows another sum than the booking", () => {
    expect(why(reading([bread, item("Shampoo", 4000, care)]), -50)).toBe("Auf dem Zettel stehen 48,00 €, gebucht sind 50,00 €. Deshalb kann ich das nicht aufteilen.");
  });
  it("says when all of it belongs elsewhere, and when nothing does", () => {
    expect(why(reading([item("Shampoo", 1295, care)]))).toBe("Alles auf dem Zettel gehört in eine andere Kategorie.");
    expect(why(reading([item("Brot", 1295, { category: "Lebensmittel" })]))).toBe("Auf dem Zettel ist nichts, was woanders hingehört.");
    expect(why(reading([bread], { complete: false }))).toBe("Deine KI konnte nicht alles auf dem Zettel lesen.");
  });
});

describe("parts of a receipt", () => {
  it("put the items of one place together", () => {
    expect(partsOf([{ ...item("Shampoo", 495), place: care }, { ...item("Seife", 199), place: care }])).toEqual([{ ...care, amount: 6.94 }]);
  });
  it("take a discount off its place and drop what is not above zero", () => {
    expect(partsOf([{ ...item("Shampoo", 495), place: care }, { ...item("Rabatt", -100), place: care }, { ...item("Pfand", -25), place: { category: "Lebensmittel" } }])).toEqual([{ ...care, amount: 3.95 }]);
  });
});
