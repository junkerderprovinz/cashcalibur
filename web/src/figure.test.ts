import { expect, test } from "vitest";
import raw from "./figure-parts.json";
import { figures, type FigureData, type Recipe } from "./figure.ts";
import { lookHistory } from "./look-history.ts";

const data = raw as unknown as FigureData;
const figure = figures(data);
const meets = (parts: Recipe, rule: Record<string, string[]>) => Object.entries(rule).every(([key, values]) => values.includes(parts[key]));
/** The same numbers every time, spread like chance. */
const chance = (seed: number) => () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };

test("the dice keep every rule and never throw what is there already", () => {
  const random = chance(7);
  let look = figure.start();
  for (let i = 0; i < 1500; i++) {
    const next = figure.roll(look, random);
    expect([...data.dice.rules, ...data.clashes].filter((rule) => meets(next.parts, rule))).toEqual([]);
    expect(figure.appearance(next)).not.toBe(figure.appearance(look));
    look = next;
  }
});

test("by hand only parts that are in each other's way go", () => {
  let look = figure.start();
  for (const [key, value] of [["beard", "full"], ["mouth", "red-lips"], ["eyes", "lashes"], ["top", "blouse"], ["hairColour", "pink"], ["face", "wrinkles"]]) look = figure.change(look, key, value);
  expect(look.parts).toMatchObject({ beard: "full", mouth: "red-lips", eyes: "lashes", top: "blouse", hairColour: "pink", face: "wrinkles" });
});

test("what was chosen last stays when two parts are in each other's way", () => {
  for (const rule of data.clashes) for (const last of Object.keys(rule)) {
    let look = figure.start();
    for (const key of [...Object.keys(rule).filter((k) => k !== last), last]) look = figure.change(look, key, rule[key][0]);
    expect(look.parts[last]).toBe(rule[last][0]);
    expect(data.clashes.filter((other) => meets(look.parts, other))).toEqual([]);
  }
});

test("hair takes off a hat that hides all of it", () => {
  const veiled = figure.change(figure.start(), "hat", "hijab");
  expect(figure.change(veiled, "hair", "bob").parts).toMatchObject({ hair: "bob", hat: "" });
  expect(figure.change(veiled, "hairColour", "black").parts.hat).toBe("hijab");
});

test("a part keeps its own colour until it is given another one", () => {
  const straw = figure.change(figure.start(), "hat", "straw-hat");
  const own = figure.colourOf(straw, "hatColour");
  expect(data.parts.hat["straw-hat"].ownColours).toContain(own);
  const violet = figure.change(straw, "hatColour", "violet");
  expect(figure.colourOf(violet, "hatColour")).toBe("violet");
  const chef = figure.change(violet, "hat", "chef-hat");
  expect(data.parts.hat["chef-hat"].ownColours).toContain(figure.colourOf(chef, "hatColour"));
});

test("a beard has the colour of the hair until it gets its own", () => {
  const { hair } = data.palettes;
  const bearded = figure.change(figure.change(figure.start(), "beard", "full"), "hairColour", "copper");
  expect(figure.order(bearded).colours).toMatchObject({ hair: hair.copper.hex, brows: hair.copper.hex, beard: hair.copper.hex });
  const grey = figure.change(bearded, "beardColour", "grey");
  expect(figure.order(grey).colours).toMatchObject({ hair: hair.copper.hex, beard: hair.grey.hex });
});

test("the colour of a part that is missing makes no difference", () => {
  const plain = figure.start();
  expect(figure.appearance(figure.change(plain, "hatColour", "pink"))).toBe(figure.appearance(plain));
  const capped = figure.change(plain, "hat", "cap");
  expect(figure.appearance(figure.change(capped, "hatColour", "pink"))).not.toBe(figure.appearance(capped));
});

test("a recipe comes back as the figure it was made from", () => {
  const random = chance(3);
  for (let i = 0; i < 200; i++) {
    const look = figure.roll(figure.start(), random);
    const recipe = figure.recipe(look), again = figure.start(JSON.parse(JSON.stringify(recipe)));
    expect(figure.recipe(again)).toEqual(recipe);
    expect(figure.appearance(again)).toBe(figure.appearance(look));
  }
  const violet = figure.change(figure.change(figure.start(), "hat", "straw-hat"), "hatColour", "violet");
  expect(figure.recipe(figure.start(figure.recipe(violet))).hatColour).toBe("violet");
});

test("what a recipe names but nobody knows any more falls back to the start", () => {
  const start = figure.recipe(figure.start());
  expect(figure.recipe(figure.start({ hair: "wig", hatColour: "neon", tail: "long" }))).toEqual(start);
  expect(figure.recipe(figure.start({ ...start, hair: "" })).hair).toBe("");
});

test("the server takes every value a recipe can hold", () => {
  const keys = Object.keys(figure.recipe(figure.start()));
  expect(keys.length).toBeLessThanOrEqual(32);
  const values = data.groups.flatMap((g) => [...g.values, ...(g.colour?.values ?? [])]);
  expect([...keys, ...values].filter((v) => !/^[A-Za-z0-9_#-]{0,40}$/.test(v))).toEqual([]);
});

test("every picture a part names is there and nothing else", () => {
  const layers = Object.keys(data.layers);
  const text = (v: unknown): string[] => (typeof v === "string" ? [v] : []);
  const named = new Set([data.body, ...Object.values(data.parts).flatMap((g) => Object.values(g)).flatMap((p) => [p.image, p.back, p.back2, p.second, p.shadow, p.hairMask, p.hairShadow, p.hairWindow, p.closeMask, p.overMask, p.bandHair, p.bandShadow, p.bodyMask, p.front, p.skin, p.temples, p.iris, p.shine]).flatMap(text)]);
  expect([...named].sort()).toEqual([...layers].sort());
  const files = Object.keys(import.meta.glob("../public/figure/**/*.webp")).map((path) => path.slice("../public/figure/".length, -".webp".length));
  expect(files.sort()).toEqual(layers.flatMap((l) => (data.layers[l].length === 4 ? [l, `small/${l}`] : [l])).sort());
});

test("every group shows parts that exist", () => {
  for (const g of data.groups) if (g.id !== "skin") for (const v of g.values) if (v) expect(data.parts[g.id][v]?.name, `${g.id} ${v}`).toBeTruthy();
});

test("eyes that are drawn dark already need no iris in that colour", () => {
  const eyes = (look: ReturnType<typeof figure.start>) => figure.order(look).colours.eyes;
  const open = figure.change(figure.start(), "eyeColour", data.parts.eyes.open.irisDrawn!);
  expect(eyes(open)).toBe("");
  expect(eyes(figure.change(open, "eyeColour", "blue"))).toBe(data.palettes.eye.blue.hex);
  expect(eyes(figure.change(open, "eyes", "round"))).toBe(data.palettes.eye[data.parts.eyes.open.irisDrawn!].hex);
});

test("the colour of closed eyes makes no difference", () => {
  const closed = figure.change(figure.start(), "eyes", "calm-closed");
  expect(figure.appearance(figure.change(closed, "eyeColour", "blue"))).toBe(figure.appearance(closed));
  const open = figure.start();
  expect(figure.appearance(figure.change(open, "eyeColour", "blue"))).not.toBe(figure.appearance(open));
});

test("stubble below light hair is darker, also when the colour is its own", () => {
  const { hair } = data.palettes, [light, dark] = Object.entries(data.parts.beard.stubble.colourSwap!)[0];
  const stubble = figure.change(figure.change(figure.start(), "beard", "stubble"), "hairColour", light);
  expect(figure.order(stubble).colours).toMatchObject({ hair: hair[light].hex, beard: hair[dark].hex });
  expect(figure.order(figure.change(figure.change(stubble, "hairColour", "black"), "beardColour", light)).colours.beard).toBe(hair[dark].hex);
  expect(figure.order(figure.change(stubble, "beard", "full")).colours.beard).toBe(hair[light].hex);
});

test("undo walks back to the start and counts only what changed", () => {
  const history = lookHistory(figure);
  const start = history.look();
  expect(history.canUndo()).toBe(false);
  history.set("hair", start.parts.hair);
  expect(history.canUndo()).toBe(false);
  history.set("hair", "bob");
  const bob = history.look();
  history.roll();
  history.undo();
  expect(history.look()).toEqual(bob);
  history.undo();
  expect(history.look()).toEqual(start);
  expect(history.canUndo()).toBe(false);
  history.undo();
  expect(history.look()).toEqual(start);
});

test("a happy figure cheers with closed eyes and keeps everything else", () => {
  const random = chance(11);
  for (let i = 0; i < 200; i++) {
    const look = figure.roll(figure.start(), random), { eyes, mouth, ...others } = figure.happy(look).parts;
    expect(others).toEqual(Object.fromEntries(Object.entries(look.parts).filter(([key]) => key !== "eyes" && key !== "mouth")));
    expect(data.parts.eyes[eyes].name).toBe("Fröhlich zu");
    expect(mouth).toBe(["laugh", "gap", "tongue", "red-lips"].includes(look.parts.mouth) ? look.parts.mouth : "cheer");
    expect(figure.recipe(figure.happy(look)).hatColour).toBe(figure.recipe(look).hatColour);
  }
});
