import { expect, test } from "vitest";
import { flickerCode, frames } from "./flicker.ts";

test("a code gets its lengths and both check digits", () => expect(flickerCode("0248A0120452019980812345678")).toBe("0D85012045201998041234567855"));
test("letters are sent as their codes", () => expect(flickerCode("0128401123402AB")).toBe("088201123442414282"));
test("something else is no code", () => {
  expect(flickerCode("Bitte bestätigen")).toBeUndefined();
  expect(flickerCode("0248A01204520199808123")).toBeUndefined();
  expect(flickerCode("0048080")).toBeUndefined();
});
test("the clock blinks while the bits stand still", () => {
  const all = frames("0D");
  expect(all).toHaveLength(12);
  expect(all.slice(0, 2)).toEqual([[true, true, true, true, true], [false, true, true, true, true]]);
  expect(all.slice(-4, -2)).toEqual([[true, true, false, true, true], [false, true, false, true, true]]);
});
