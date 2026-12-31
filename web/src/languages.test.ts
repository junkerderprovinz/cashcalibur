import { describe, expect, test, vi } from "vitest";
import names from "../../server/src/names.rs?raw";
import { AREAS, de } from "./languages/de.ts";
import { NAMES } from "./languages/names.ts";

const files = import.meta.glob<string>(["./*.ts", "./*.tsx", "!./*.test.ts"], { query: "?raw", import: "default", eager: true });
const sources = Object.values(files).join("\n");
const places = (text: string) => [...new Set(text.match(/\{\w+\}/g) ?? [])].sort().join();

describe("the German wording", () => {
  test("has the same places for values as the English one", () => {
    expect(Object.entries(de).filter(([english, german]) => places(english) !== places(german))).toEqual([]);
  });
  test("stands in one area only", () => {
    const all = Object.values(AREAS).flatMap((area) => Object.keys(area));
    expect(all.filter((message, i) => all.indexOf(message) !== i)).toEqual([]);
  });
  test("belongs to a sentence the app says", () => {
    expect(Object.keys(de).filter((message) => !sources.includes(JSON.stringify(message)))).toEqual([]);
  });
});

test("the exports name the categories as the page does", () => {
  const exported = [...names.matchAll(/\("([^"]+)", "([^"]+)"\)/g)].map(([, stored, english]) => [stored, english]);
  expect(exported.length).toBeGreaterThan(100);
  expect(exported.filter(([stored, english]) => NAMES[stored] !== english)).toEqual([]);
});

describe("a sentence", () => {
  async function speaking(code: string) {
    vi.resetModules();
    vi.stubGlobal("localStorage", { getItem: () => code });
    return import("./i18n.ts");
  }
  test("comes in the chosen language", { timeout: 30_000 }, async () => {
    expect((await speaking("de")).t("Cancel")).toBe("Abbrechen");
    expect((await speaking("en")).t("Cancel")).toBe("Cancel");
  });
  test("follows the browser until somebody chooses", { timeout: 30_000 }, async () => {
    expect((await speaking("")).language).toBe("de");
  });
});
