import { expect, test } from "vitest";
import { applicationIn } from "./key-file.ts";

const ID = "3f2b8a10-5c4d-4e6f-8a7b-9c0d1e2f3a4b";

test("the key file is named after its application", () => {
  expect(applicationIn(`${ID}.pem`)).toBe(ID);
});

test("a second download of the same file still names it", () => {
  expect(applicationIn(`${ID} (1).pem`)).toBe(ID);
});

test("a file that was renamed names nothing", () => {
  expect(applicationIn("enable-banking.pem")).toBeUndefined();
  expect(applicationIn(`${ID}77.pem`)).toBeUndefined();
});
