import { expect, test } from "vitest";
import { serviceOf, servicesLike } from "./ki-services.ts";

const named = (word: string) => servicesLike(word).map((s) => s.name);

test("a service goes by the name of its product and is found by its maker too", () => {
  expect(serviceOf("openai")!.name).toBe("ChatGPT");
  expect(named("openai")).toContain("ChatGPT");
  expect(named("Google")).toEqual(["Gemini"]);
  expect(named(" china ")).toEqual(["DeepSeek", "MiniMax"]);
  expect(named("gibt es nicht")).toEqual([]);
});

test("a service of one's own is found by the word on its connection", () => {
  expect(named("eigene")).toEqual(["Anderer"]);
});
