import { expect, test, vi } from "vitest";
import names from "../../server/tests/account-names.json";
import { ACCOUNT_PICTURES } from "./bank-tile.tsx";
import { RUNS, SORTS, guessSort } from "./sorts.ts";

vi.mock("./ui.tsx", () => ({}));
vi.mock("./glyph.tsx", () => ({}));

test("a name makes the same sort plain here as on the server", () => {
  expect(Object.fromEntries(Object.keys(names).map((name) => [name, guessSort(name) ?? null]))).toEqual(names);
});
test("the choice offers every sort once", () => {
  expect(RUNS.flatMap(([, sorts]) => sorts).toSorted()).toEqual(Object.keys(SORTS).toSorted());
});
test("the picture of a sort is among those to pick, and none is there twice", () => {
  const pictures = ACCOUNT_PICTURES.map(([art]) => art);
  expect(Object.values(SORTS).filter(({ art }) => !pictures.includes(art))).toEqual([]);
  expect(new Set(pictures).size).toBe(pictures.length);
});
