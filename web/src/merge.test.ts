import { expect, test } from "vitest";
import { onlyChanges } from "./merge.ts";

const opened = { name: "Zelt", target: 1000, words: ["a"] };

test("a field left alone keeps what another device has put there", () => {
  expect(onlyChanges(opened, { ...opened, name: "Großes Zelt" }, { name: "Zelt", target: 2000, words: ["a", "b"] })).toEqual({ name: "Großes Zelt", target: 2000, words: ["a", "b"] });
});

test("a field changed here wins over the other device", () => {
  expect(onlyChanges(opened, { ...opened, target: 1500, words: [] }, { name: "Hütte", target: 2000, words: ["b"] })).toEqual({ name: "Hütte", target: 1500, words: [] });
});
