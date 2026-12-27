import { expect, test, vi } from "vitest";
import { shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
const { addressOf } = await import("./pictures.ts");

test("every picture that comes along has an address", () => {
  const files = Object.keys(import.meta.glob("../public/kat/weich-*.webp")).map((path) => path.replace("../public", ""));
  expect(files.map((file) => addressOf(file.slice("/kat/weich-".length, -".webp".length)))).toEqual(files);
});
test.each(["x/../../icons/logo", "a?b", "a#b", "a%2fb", "", null])("%j is the name of no picture", (art) => {
  expect(addressOf(art)).toBeUndefined();
});
