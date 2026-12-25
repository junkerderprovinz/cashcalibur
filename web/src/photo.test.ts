import { expect, test } from "vitest";
import { middleOf } from "./photo.ts";

test("a photo is cut to the square in its middle", () => {
  expect(middleOf(4000, 3000)).toEqual({ x: 500, y: 0, side: 3000 });
  expect(middleOf(3000, 4000)).toEqual({ x: 0, y: 500, side: 3000 });
  expect(middleOf(300, 300)).toEqual({ x: 0, y: 0, side: 300 });
});
