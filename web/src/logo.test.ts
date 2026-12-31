import { DEFAULT_ACCENT, oklch } from "@glimstone/core";
import { expect, test } from "vitest";
import { GOLDS, inAccent, tint } from "./logo-colour.ts";
import logo from "./logo.svg?raw";

const LOGO = `<g id="ring"><path fill="${GOLDS[0]}"/><path fill="${GOLDS[2]}"/></g><g id="stone"/><g id="sword"><path fill="#e6bc59"/></g>`;

test("the logo stays golden with the standard accent", () => {
  expect(inAccent(LOGO, DEFAULT_ACCENT)).toBe(LOGO);
  expect(inAccent(LOGO, DEFAULT_ACCENT.toLowerCase())).toBe(LOGO);
});
test("another accent colours the rim and leaves the sword golden", () => {
  const blue = inAccent(LOGO, "#339AF0");
  for (const gold of GOLDS) expect(blue).not.toContain(gold);
  expect(blue).toContain('fill="#e6bc59"');
});
test("a tint has the hue of the accent and keeps the steps of the gold", () => {
  for (const accent of ["#339AF0", "#40C057", "#FA5252", "#9775FA", "#22B8CF"]) {
    const [light, middle, deep] = GOLDS.map((gold) => oklch(tint(gold, accent)));
    for (const colour of [light, middle, deep]) expect(Math.abs(((colour.h - oklch(accent).h + 540) % 360) - 180)).toBeLessThan(3);
    expect(light.l).toBeGreaterThan(middle.l + 0.04);
    expect(middle.l).toBeGreaterThan(deep.l + 0.04);
  }
});
test("a grey accent gives a grey rim", () => {
  expect(oklch(tint(GOLDS[0], "#888888")).c).toBeLessThan(0.01);
});
test("the logo falls into four sheets for the sign-in page, the sword on top", () => {
  expect([...logo.matchAll(/<g id="(\w+)"(?: data-sheet="(\d)")?>/g)].map(([, part, sheet]) => [part, sheet])).toEqual([["ring", undefined], ["rays", "1"], ["stone", "2"], ["sword", "3"]]);
});
