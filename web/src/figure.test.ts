import { expect, test } from "vitest";
import { figure, heads } from "./figure-heads.ts";
import type { Look, Recipe } from "./figure.ts";
import { lookHistory } from "./look-history.ts";

const { data } = heads.adult;
const names = Object.keys(heads);
const looks = (...changes: [key: string, value: string][]) => changes.reduce<Look>((look, [key, value]) => figure.change(look, key, value), figure.start());
const meets = (parts: Recipe, rule: Record<string, string[]>) => Object.entries(rule).every(([key, values]) => values.includes(parts[key]));
/** The same numbers every time, spread like chance. */
const chance = (seed: number) => () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };

test.each(names)("the dice keep the head, every rule and never throw what is there already: %s", (head) => {
  const random = chance(7), { dice, clashes } = heads[head].data;
  let look = figure.start({ head });
  for (let i = 0; i < 1500; i++) {
    const next = figure.roll(look, random);
    expect(next.parts.head).toBe(head);
    expect([...dice.rules, ...clashes].filter((rule) => meets(next.parts, rule))).toEqual([]);
    expect(Object.entries(next.parts).filter(([key, value]) => dice.weights[key]?.[value] === 0)).toEqual([]);
    expect(figure.appearance(next)).not.toBe(figure.appearance(look));
    look = next;
  }
});

test("by hand only parts that are in each other's way go", () => {
  let look = figure.start();
  for (const [key, value] of [["beard", "full"], ["mouth", "red-lips"], ["eyes", "lashes"], ["top", "blouse"], ["hairColour", "pink"], ["face", "wrinkles"]]) look = figure.change(look, key, value);
  expect(look.parts).toMatchObject({ beard: "full", mouth: "red-lips", eyes: "lashes", top: "blouse", hairColour: "pink", face: "wrinkles" });
});

test.each(names)("what was chosen last stays when two parts are in each other's way: %s", (head) => {
  const { clashes } = heads[head].data;
  for (const rule of clashes) for (const last of Object.keys(rule)) for (const value of rule[last]) {
    const others = Object.keys(rule).filter((k) => k !== last);
    for (let i = 0; i < Math.max(...others.map((k) => rule[k].length)); i++) {
      const before = others.reduce((look, key) => figure.change(look, key, rule[key][i % rule[key].length]), figure.start({ head }));
      const { parts } = figure.change(before, last, value);
      expect(parts[last]).toBe(value);
      expect(clashes.filter((other) => meets(parts, other))).toEqual([]);
    }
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

test.each(names)("a recipe comes back as the figure it was made from: %s", (head) => {
  const random = chance(3);
  for (let i = 0; i < 200; i++) {
    const look = figure.roll(figure.start({ head }), random);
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

test("a figure from before there was a choice of heads is a grown-up and looks the same", () => {
  const random = chance(5);
  for (let i = 0; i < 200; i++) {
    const look = figure.roll(figure.start(), random), { head, ...old } = figure.recipe(look);
    expect(head).toBe("adult");
    expect(figure.order(figure.start(old))).toEqual(figure.order(look));
  }
  expect(figure.start({ head: "robot", hair: "bob" }).parts).toMatchObject({ head: "adult", hair: "bob" });
});

test("another head keeps what fits it and replaces the rest", () => {
  const old = looks(["hair", "receding"], ["hairColour", "grey"], ["beard", "full"], ["mouth", "red-lips"], ["top", "suit"], ["glasses", "reading"], ["skin", "honey"]);
  const child = figure.change(old, "head", "child");
  expect(child.parts).toMatchObject({ head: "child", hair: "buzz", hairColour: "dark-blond", mouth: "smile", top: "shirt", glasses: "round", skin: "honey" });
  expect(Object.keys(figure.recipe(child)).filter((key) => key.startsWith("beard"))).toEqual([]);
  expect(figure.appearance(child)).not.toBe(figure.appearance(old));
});

test("the way back brings everything back except what was chosen anew", () => {
  const old = looks(["hair", "receding"], ["hairColour", "grey"], ["beard", "full"], ["top", "suit"], ["topColour", "coral"]);
  const child = figure.change(old, "head", "child");
  expect(figure.recipe(figure.change(child, "head", "adult"))).toEqual(figure.recipe(old));
  const spiky = figure.change(figure.change(child, "hair", "spiky"), "hat", "propeller-cap");
  const back = figure.change(spiky, "head", "adult");
  expect(back.parts).toMatchObject({ hair: "tousled", hat: "cap", hairColour: "grey", beard: "full", top: "suit" });
  expect(figure.change(back, "head", "child").parts).toMatchObject({ hair: "spiky", hat: "propeller-cap" });
});

test("a colour given to a part stays with the one that takes its place, both ways", () => {
  const child = figure.change(looks(["hat", "bobble-hat"], ["hatColour", "violet"]), "head", "child");
  const propeller = figure.change(figure.change(child, "hat", "propeller-cap"), "hatColour", "coral");
  const cap = figure.change(propeller, "head", "adult");
  expect(figure.colourOf(cap, "hatColour")).toBe("coral");
  expect(figure.colourOf(figure.change(cap, "head", "child"), "hatColour")).toBe("coral");
  const shirt = figure.change(figure.change(looks(["top", "suit"]), "head", "child"), "topColour", "pink");
  expect(figure.colourOf(figure.change(shirt, "head", "adult"), "topColour")).toBe("pink");
});

test("no head wears what it does not have or what is in each other's way", () => {
  const random = chance(13);
  for (const from of names) for (const to of names) for (let i = 0; i < 300; i++) {
    const { parts } = figure.change(figure.roll(figure.start({ head: from }), random), "head", to), { groups, clashes } = heads[to].data;
    expect(groups.flatMap((g) => [[g.id, g.values], ...(g.colour ? [[g.colour.key, g.colour.values]] : [])] as [string, string[]][]).filter(([key, known]) => !known.includes(parts[key]))).toEqual([]);
    expect(clashes.filter((rule) => meets(parts, rule))).toEqual([]);
  }
});

test("everything one head has and another does not has something in its place there", () => {
  const choices = (head: string) => heads[head].data.groups.flatMap((g) => [[g.id, g.values], ...(g.colour ? [[g.colour.key, g.colour.values]] : [])] as [string, string[]][]);
  for (const to of names) for (const from of names) for (const [key, values] of choices(from)) {
    const known = choices(to).find(([other]) => other === key)?.[1], swaps = heads[to].data.swaps[key] ?? {};
    if (known) expect(values.filter((v) => !known.includes(v) && !known.includes(swaps[v])), `${from} to ${to}, ${key}`).toEqual([]);
  }
});

test("a choice comes back after any way round the heads", () => {
  const chosen = looks(["head", "older"], ["hair", "perm"], ["hairColour", "silver"], ["beard", "imperial"], ["beardColour", "dark-grey"], ["glasses", "half-moon"], ["hat", "ivy-cap"], ["hatColour", "coral"]);
  const adult = figure.change(chosen, "head", "adult"), child = figure.change(adult, "head", "child");
  expect(adult.parts).toMatchObject({ hair: "short-curls", hairColour: "grey", beard: "walrus", beardColour: "grey", glasses: "reading", hat: "flat-cap" });
  expect(child.parts).toMatchObject({ hair: "short-curls", hairColour: "blond", glasses: "round", hat: "flat-cap" });
  expect(figure.colourOf(child, "hatColour")).toBe("coral");
  expect(figure.recipe(figure.change(child, "head", "older"))).toEqual(figure.recipe(chosen));
  expect(figure.recipe(figure.change(figure.change(child, "head", "adult"), "head", "older"))).toEqual(figure.recipe(chosen));
});

const to = (look: Look, head: string) => figure.change(look, "head", head);

test.each(names)("a head nobody has touched shows its own looks: %s", (head) => {
  const fresh = figure.recipe(figure.start({ head, skin: "honey" }));
  for (const from of names.filter((name) => name !== head)) {
    expect(figure.recipe(to(figure.start({ head: from, skin: "honey" }), head)), from).toEqual(fresh);
    expect(figure.recipe(to(figure.roll(figure.start({ head: from }), chance(3)), head)).hair, from).toBe(fresh.hair);
  }
  expect(fresh).toMatchObject({ ...heads[head].data.start, skin: "honey" });
});

test("a saved figure gives way to the looks of another head and comes back", () => {
  const saved = figure.start({ ...figure.recipe(figure.start()), hair: "afro", hat: "straw-hat", glasses: "round" });
  expect(figure.recipe(to(saved, "woman"))).toEqual(figure.recipe(figure.start({ head: "woman" })));
  expect(figure.recipe(to(to(saved, "woman"), "adult"))).toEqual(figure.recipe(saved));
});

test("what somebody chose by hand goes on every head", () => {
  const chosen = looks(["hair", "afro"], ["glasses", "round"], ["topColour", "pink"]);
  const woman = to(chosen, "woman");
  expect(woman.parts).toMatchObject({ hair: "afro", glasses: "round", topColour: "pink", top: heads.woman.data.start.top, eyes: heads.woman.data.start.eyes });
  expect(to(woman, "older").parts).toMatchObject({ hair: "afro", glasses: "round", topColour: "pink", top: heads.older.data.start.top });
  expect(figure.recipe(to(woman, "adult"))).toEqual(figure.recipe(chosen));
});

test("a choice that is what the first head had anyway still counts", () => {
  const short = figure.change(to(figure.start(), "woman"), "hair", heads.adult.data.start.hair);
  expect(to(short, "older-woman").parts.hair).toBe(heads.adult.data.start.hair);
});

test("a beard stays with the man, and a woman can still get one", () => {
  const bearded = to(looks(["beard", "bushy"]), "woman");
  expect(bearded.parts.beard).toBe("");
  expect(figure.change(bearded, "beard", "full").parts.beard).toBe("full");
});

test("lines chosen for a grown-up go on the older head, which has its own, and come back", () => {
  const lined = figure.start({ hair: "bob", face: "wrinkles" });
  expect(lined.parts).toMatchObject({ head: "adult", face: "wrinkles" });
  const older = figure.change(lined, "head", "older");
  expect(older.parts.face).toBe("");
  expect(figure.change(older, "head", "adult").parts.face).toBe("wrinkles");
});

test("heads share the pictures that are the same", () => {
  const seen = new Set<string>();
  for (const head of ["adult", "older", "woman", "older-woman", "child", "girl"]) {
    const layers = Object.keys(heads[head].data.layers), folder = head === "adult" ? /^[^/]+$/ : new RegExp(`^${head}/`);
    expect(layers.filter((name) => !folder.test(name) && !seen.has(name)), head).toEqual([]);
    if (!["adult", "child"].includes(head)) expect(layers.filter((name) => seen.has(name)).length, head).toBeGreaterThan(layers.length / 2);
    layers.forEach((name) => seen.add(name));
  }
});

test("the heads and the skin come first, and only children have no beards", () => {
  const kinds = Object.fromEntries(names.map((head) => [head, figure.kinds(figure.start({ head }))]));
  expect(names.map((head) => figure.nameOf(figure.start(), kinds.adult[0], head))).toEqual(["Frau", "Mädchen", "Ältere Frau", "Mann", "Junge", "Älterer Mann"]);
  expect(kinds.adult.slice(0, 3).map((k) => k.word)).toEqual(["Figur", "Haut", "Haare"]);
  expect(kinds.adult[0].values).toEqual(names);
  const ids = kinds.adult.map((k) => k.id);
  for (const head of names) expect(kinds[head].map((k) => k.id), head).toEqual(ids.filter((id) => id !== "beard" || !["girl", "child"].includes(head)));
  expect(figure.describe(figure.start({ head: "child" }))).toMatch(/^Figur: Junge, Haut: /);
});

test.each(names)("the server takes every value a recipe can hold: %s", (head) => {
  const keys = Object.keys(figure.recipe(figure.start({ head })));
  expect(keys.length).toBeLessThanOrEqual(32);
  const values = heads[head].data.groups.flatMap((g) => [...g.values, ...(g.colour?.values ?? [])]).concat(names);
  expect([...keys, ...values].filter((v) => !/^[A-Za-z0-9_#-]{0,40}$/.test(v))).toEqual([]);
});

test("every picture a part names is there and nothing else", () => {
  const text = (v: unknown): string[] => (typeof v === "string" ? [v] : []);
  const wanted = new Set<string>();
  for (const { data } of Object.values(heads)) {
    const layers = Object.keys(data.layers);
    const named = new Set([data.body, ...Object.values(data.parts).flatMap((g) => Object.values(g)).flatMap((p) => [p.image, p.back, p.back2, p.second, p.shadow, p.hairMask, p.hairShadow, p.hairWindow, p.closeMask, p.overMask, p.bandHair, p.bandShadow, p.bodyMask, p.front, p.skin, p.temples, p.iris, p.shine]).flatMap(text)]);
    expect([...named].sort()).toEqual([...layers].sort());
    for (const l of layers) for (const file of data.layers[l].length === 4 ? [l, `small/${l}`] : [l]) wanted.add(file);
  }
  const files = Object.keys(import.meta.glob("../public/figure/**/*.webp")).map((path) => path.slice("../public/figure/".length, -".webp".length));
  expect(files.sort()).toEqual([...wanted].sort());
});

test.each(names)("every group shows parts that exist: %s", (head) => {
  const { groups, parts } = heads[head].data;
  for (const g of groups) if (g.id !== "skin") for (const v of g.values) if (v) expect(parts[g.id][v]?.name, `${g.id} ${v}`).toBeTruthy();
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

test.each(names)("a happy figure cheers with closed eyes and keeps everything else: %s", (head) => {
  const random = chance(11);
  for (let i = 0; i < 200; i++) {
    const look = figure.roll(figure.start({ head }), random), { eyes, mouth, ...others } = figure.happy(look).parts;
    expect(others).toEqual(Object.fromEntries(Object.entries(look.parts).filter(([key]) => key !== "eyes" && key !== "mouth")));
    expect(heads[head].data.parts.eyes[eyes].name).toBe("Fröhlich zu");
    expect(mouth).toBe(["laugh", "gap", "tongue", "red-lips"].includes(look.parts.mouth) ? look.parts.mouth : "cheer");
    expect(figure.recipe(figure.happy(look)).hatColour).toBe(figure.recipe(look).hatColour);
  }
});

test("undo takes back the change of the head", () => {
  const history = lookHistory(figure, { hair: "receding", beard: "full" });
  const start = history.look();
  history.set("head", "adult");
  expect(history.canUndo()).toBe(false);
  history.set("head", "child");
  history.roll();
  expect(history.look().parts.head).toBe("child");
  history.undo();
  history.undo();
  expect(history.look()).toEqual(start);
});
