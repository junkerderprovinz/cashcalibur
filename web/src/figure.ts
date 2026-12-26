export type Recipe = Record<string, string>;
/** The left, the top and the side of a square, as shares of the whole picture. */
export type Cut = [x: number, y: number, side: number];
export interface Part {
  name?: string; palette?: string; fixedColour?: string; secondColour?: string; ownColours?: string[];
  image?: string; back?: string; back2?: string; second?: string; shadow?: string; front?: string; skin?: string; temples?: string; iris?: string; shine?: string;
  hairMask?: string; hairShadow?: string; bodyMask?: string;
  /** On a hat: hair seen through a gap in it, the mask for hair that lies close, and the one for full hair that falls over it. */
  hairWindow?: string; closeMask?: string; overMask?: string;
  /** On dense hair: the strands that fall over the ends of a headband, and their shadow on it. */
  bandHair?: string; bandShadow?: string;
  brows?: string; underHat?: string; hairSwap?: Record<string, string>; press?: Press; place?: "neck" | "ear" | "earTop" | "face";
  /** The eye colour these eyes are drawn in already. */
  irisDrawn?: string;
  /** Colours of the hair that look wrong on this beard, with the ones to take instead. */
  colourSwap?: Record<string, string>;
  /** How far a hat moves on certain hair, in pixels of the full picture. */
  shift?: Record<string, [x: number, y: number]>;
  close?: boolean; full?: boolean; bald?: boolean; open?: boolean; band?: boolean;
  /** How much of its strength a thin beard has on light skin, where it stands out more. */
  thin?: number;
  /** Whether the left and the right ear can be seen. */
  earsFree?: [boolean, boolean];
  hidesHair?: boolean; neckFree?: boolean; overBeard?: boolean; beforeSkin?: boolean; hidden?: boolean;
}
export interface Press { left: number; right: number; leftEdge: number; rightEdge: number; height: number }
export interface Group { id: string; title: string; word: string; values: string[]; none?: string; colour?: { key: string; palette: string; values: string[] } }
/** `depth` leads from the skin as it is drawn, 0, to the darkest, 1. Below 0 it gets lighter. `tone` is the undertone, a factor for red, green and blue. */
export interface Skin { depth: number; tone?: [red: number, green: number, blue: number] }
/** A rule names groups with the values that must not meet. */
export type Rule = Record<string, string[]>;
export interface FigureData {
  size: number; small: number; body: string;
  groups: Group[];
  palettes: Record<string, Record<string, { name: string; hex: string } & Partial<Skin>>>;
  clashes: Rule[];
  dice: { weights: Record<string, Record<string, number>>; rules: Rule[] };
  parts: Record<string, Record<string, Part>>;
  /** The box of a picture that holds anything, and its width where that is not the full one. */
  layers: Record<string, number[]>;
  skinCurves: { light: number[][]; dark: number[][] };
}

/** One value for every group and colour. `given` names the part a colour was chosen for by hand. */
export interface Look { parts: Recipe; given: Recipe }
/** What the painter needs: the parts and every colour as a hex value. Eyes without one keep the colour they are drawn in. */
export interface Order { parts: Recipe; colours: Record<string, string>; skin: Skin }

const START: Recipe = { skin: "light", eyes: "open", eyeColour: "dark-brown", mouth: "smile", hair: "short", hairColour: "dark-brown", frameColour: "navy", hatColour: "sky", top: "sweater", topColour: "turquoise" };
const CUTS: Record<string, Cut> = { skin: [0.17, 0.1, 0.64], eyes: [0.34, 0.23, 0.42], brows: [0.36, 0.19, 0.4], mouth: [0.35, 0.35, 0.38], hair: [0.1, 0.01, 0.8], beard: [0.24, 0.24, 0.54], glasses: [0.25, 0.17, 0.58], hat: [0.1, 0, 0.8], top: [0.17, 0.33, 0.67], face: [0.29, 0.22, 0.47], jewellery: [0.24, 0.24, 0.54] };
const CUTS_BY_PLACE: Record<string, Cut> = { neck: [0.24, 0.48, 0.5], ear: [0.16, 0.28, 0.46], earTop: [0.16, 0.22, 0.46], face: [0.3, 0.3, 0.4] };

/** Mouths a figure keeps when it is happy, because they laugh already or belong to its face. */
const HAPPY_MOUTHS = ["laugh", "gap", "tongue", "red-lips"];

const breaks = (parts: Recipe, rule: Rule) => Object.entries(rule).every(([key, values]) => values.includes(parts[key]));

export type Figures = ReturnType<typeof figures>;
/** The rules by which a figure is put together. */
export function figures({ groups, palettes, clashes, dice, parts }: FigureData) {
  const values: Record<string, string[]> = Object.fromEntries(groups.flatMap((g) => [[g.id, g.values], ...(g.colour ? [[g.colour.key, g.colour.values]] : [])]));
  const coloured = Object.fromEntries(groups.flatMap((g) => (g.colour ? [[g.colour.key, g]] : [])));
  const partOf = (look: Look, group: string): Part | undefined => parts[group]?.[look.parts[group]];

  /** A straw hat is straw until somebody gives that very hat another colour. */
  function colourOf(look: Look, key: string) {
    const group = coloured[key].id, own = partOf(look, group)?.ownColours, wanted = look.parts[key];
    return !own || own.includes(wanted) || look.given[key] === look.parts[group] ? wanted : own[0];
  }
  /** Hair without a cut still shows its colour in the brows. */
  function showsColour(look: Look, group: string) {
    if (group === "eyes") return !!partOf(look, group)?.iris;
    return group === "hair" || !!look.parts[group];
  }
  /** Two figures with the same answer look the same. */
  function appearance(look: Look) {
    return Object.keys(values).map((key) => {
      const g = coloured[key];
      if (!g) return look.parts[key];
      return showsColour(look, g.id) ? colourOf(look, key) || look.parts.hairColour : "";
    }).join("|");
  }
  function recipe(look: Look): Recipe {
    return Object.fromEntries(Object.keys(values).map((key) => [key, coloured[key] ? colourOf(look, key) : look.parts[key]]));
  }
  /** The figure of a stored recipe. A value nobody knows any more falls back to the start. */
  function start(from: Recipe = {}): Look {
    const all = Object.fromEntries(Object.entries(values).map(([key, known]) => [key, [from[key], START[key], ""].find((v) => v !== undefined && known.includes(v)) ?? known[0]]));
    const given = Object.keys(coloured).filter((key) => all[key] === from[key]).map((key) => [key, all[coloured[key].id]]);
    return { parts: all, given: Object.fromEntries(given) };
  }

  /** Lets go of what is in the way of the part chosen last. Hair changes its cut before it goes. */
  function settle(all: Recipe, last: string) {
    for (let rule; (rule = clashes.find((c) => breaks(all, c)));) {
      const key = Object.keys(rule).find((k) => k !== last)!;
      const fits = (v: string) => !clashes.some((c) => key in c && breaks({ ...all, [key]: v }, c));
      const others = key === "hair" ? [...values[key].filter(Boolean), ""] : values[key];
      all = { ...all, [key]: others.find(fits) ?? "" };
    }
    return all;
  }
  function change(look: Look, key: string, value: string): Look {
    const next = { ...look.parts, [key]: value };
    if (key === "hair" && partOf(look, "hat")?.hidesHair) next.hat = "";
    const given = coloured[key] ? { ...look.given, [key]: look.parts[coloured[key].id] } : look.given;
    return { parts: settle(next, key), given };
  }
  /** A figure by chance that looks different from the one there is. */
  function roll(before: Look, random = Math.random): Look {
    const draw = (key: string) => {
      const all = Object.entries(dice.weights[key]);
      let left = random() * all.reduce((sum, [, weight]) => sum + weight, 0);
      return (all.find(([, weight]) => (left -= weight) < 0) ?? all[0])[0];
    };
    for (;;) {
      const look: Look = { parts: Object.fromEntries(Object.keys(values).map((key) => [key, draw(key)])), given: {} };
      for (const [key, g] of Object.entries(coloured)) {
        const own = partOf(look, g.id)?.ownColours;
        if (own) look.parts[key] = own[Math.floor(random() * own.length)];
      }
      if (![...dice.rules, ...clashes].some((rule) => breaks(look.parts, rule)) && appearance(look) !== appearance(before)) return look;
    }
  }

  const hairOf = (look: Look) => palettes.hair[look.parts.hairColour];
  const nameOf = (g: Group, value: string) => (value ? (g.id === "skin" ? palettes.skin[value].name : parts[g.id][value].name!) : g.none!);
  /** The same figure when it is happy. Brows that came with the eyes change with them. */
  function happy(look: Look): Look {
    const { mouth } = look.parts;
    return { ...look, parts: { ...look.parts, eyes: "happy-closed", mouth: HAPPY_MOUTHS.includes(mouth) ? mouth : "cheer" } };
  }
  return {
    groups, start, change, roll, happy, recipe, appearance, colourOf, nameOf, hairOf,
    order(look: Look): Order {
      const hair = hairOf(look).hex;
      const colours = Object.values(coloured).map((g) => [g.id, palettes[g.colour!.palette][colourOf(look, g.colour!.key)]?.hex ?? hair]);
      const seen: Record<string, string> = { ...Object.fromEntries(colours), brows: hair };
      if (partOf(look, "eyes")?.irisDrawn === look.parts.eyeColour) seen.eyes = "";
      const swapped = partOf(look, "beard")?.colourSwap?.[look.parts.beardColour || look.parts.hairColour];
      if (swapped) seen.beard = palettes.hair[swapped].hex;
      return { parts: look.parts, colours: seen, skin: palettes.skin[look.parts.skin] as Skin };
    },
    /** What a tile shows of the figure. */
    cutOf: (group: string, value: string): Cut => CUTS_BY_PLACE[parts[group]?.[value]?.place ?? ""] ?? CUTS[group],
    swatch: (g: Group, value: string) => palettes[g.colour?.palette ?? g.id][value],
    describe: (look: Look) => groups.filter((g) => look.parts[g.id]).map((g) => `${g.title}: ${nameOf(g, look.parts[g.id])}`).join(", "),
  };
}
