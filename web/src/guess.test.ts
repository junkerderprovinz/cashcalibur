import { expect, test } from "vitest";
import { guess, plain } from "./guess.ts";

test("search ignores case and accents", () => {
  expect(plain("Café ÄÖÜ")).toBe("cafe aou");
});

test("a name finds the picture that fits", () => {
  expect(guess("Auto")).toBeTruthy();
  expect(guess("Fahrräder")).toBe(guess("Fahrrad"));
});

test("a name that says nothing gets no picture", () => {
  expect(guess("Xyzzy")).toBeNull();
  expect(guess("")).toBeNull();
});
