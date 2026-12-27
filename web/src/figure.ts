/** How wide the pictures of the parts are, and how wide their small versions. */
export const SIZE = 768, SMALL = 448;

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
  body: string;
  /** What a new figure with this head has on. */
  start: Recipe;
  groups: Group[];
  palettes: Record<string, Record<string, { name: string; hex: string } & Partial<Skin>>>;
  clashes: Rule[];
  dice: { weights: Record<string, Record<string, number>>; rules: Rule[] };
  /** What comes in the place of a value that only another head has. */
  swaps: Record<string, Record<string, string>>;
  parts: Record<string, Record<string, Part>>;
  /** The box of a picture that holds anything, and its width where that is not the full one. */
  layers: Record<string, number[]>;
  skinCurves: { light: number[][]; dark: number[][] };
}

/** One kind of head with everything that fits on it. */
export interface Head {
  name: string; data: FigureData; woman?: boolean;
  /** What a tile shows of the figure, by group, and by place for parts that have one. */
  cuts: Record<string, Cut>; cutsByPlace: Record<string, Cut>;
  /** What is kept as the picture of a person. */
  portrait: Cut;
}

interface Chosen { parts: Recipe; given: Recipe; chosen: string[] }
/** The head and one value for every group and colour it has. `given` names the part a colour belongs to, `chosen` the groups and colours somebody set by hand since the figure was opened or thrown, and `wish` holds the figure on the head it began with. */
export interface Look extends Chosen { wish?: Chosen }
/** What the painter needs: the parts and every colour as a hex value. Eyes without one keep the colour they are drawn in. */
export interface Order { parts: Recipe; colours: Record<string, string>; skin: Skin }

/** The head of a figure that names none. */
const FIRST = "adult";

/** Mouths a figure keeps when it is happy, because they laugh already or belong to its face. */
const HAPPY_MOUTHS = ["laugh", "gap", "tongue", "red-lips"];

const breaks = (parts: Recipe, rule: Rule) => Object.entries(rule).every(([key, values]) => values.includes(parts[key]));

/** What the rules need to know about one head. */
function plan({ data }: Head, choice: Group) {
  const { groups } = data;
  return {
    ...data,
    values: Object.fromEntries([choice, ...groups].flatMap((g) => [[g.id, g.values], ...(g.colour ? [[g.colour.key, g.colour.values]] : [])])) as Record<string, string[]>,
    coloured: Object.fromEntries(groups.flatMap((g) => (g.colour ? [[g.colour.key, g]] : []))),
    kinds: [choice, ...groups],
  };
}

export type Figures = ReturnType<typeof figures>;
/** The rules by which a figure is put together. */
export function figures(heads: Record<string, Head>) {
  const choice: Group = { id: "head", title: "Figur", word: "Figur", values: Object.keys(heads) };
  const plans = Object.fromEntries(Object.entries(heads).map(([id, head]) => [id, plan(head, choice)]));
  const planOf = (look: Look) => plans[look.parts.head];
  const partOf = (look: Look, group: string): Part | undefined => planOf(look).parts[group]?.[look.parts[group]];

  /** A straw hat is straw until somebody gives that very hat another colour. */
  function colourOf(look: Look, key: string) {
    const group = planOf(look).coloured[key].id, own = partOf(look, group)?.ownColours, wanted = look.parts[key];
    return !own || own.includes(wanted) || look.given[key] === look.parts[group] ? wanted : own[0];
  }
  /** Hair without a cut still shows its colour in the brows. */
  function showsColour(look: Look, group: string) {
    if (group === "eyes") return !!partOf(look, group)?.iris;
    return group === "hair" || !!look.parts[group];
  }
  /** Two figures with the same answer look the same. */
  function appearance(look: Look) {
    const { values, coloured } = planOf(look);
    return Object.keys(values).map((key) => {
      const g = coloured[key];
      if (!g) return look.parts[key];
      return showsColour(look, g.id) ? colourOf(look, key) || look.parts.hairColour : "";
    }).join("|");
  }
  function recipe(look: Look): Recipe {
    const { values, coloured } = planOf(look);
    return Object.fromEntries(Object.keys(values).map((key) => [key, coloured[key] ? colourOf(look, key) : look.parts[key]]));
  }
  /** Everything a head needs, taken from what is wanted as far as the head has it. */
  function fitting(head: string, wanted: Recipe): Recipe {
    const { values, swaps, start } = plans[head];
    return Object.fromEntries(Object.entries(values).map(([key, known]) => [key, key === "head" ? head : [wanted[key], swaps[key]?.[wanted[key]], start[key], ""].find((v) => v !== undefined && known.includes(v)) ?? known[0]]));
  }
  /** The colours a head has on at first belong to the parts it has on at first. */
  function worn(parts: Recipe): Recipe {
    const { coloured, start } = plans[parts.head];
    return Object.fromEntries(Object.entries(coloured).filter(([key, g]) => start[key] === parts[key] && start[g.id] === parts[g.id]).map(([key, g]) => [key, parts[g.id]]));
  }
  /** The figure of a stored recipe. A value nobody knows any more falls back to the start. */
  function start(from: Recipe = {}): Look {
    const head = choice.values.includes(from.head) ? from.head : FIRST, parts = fitting(head, from), { coloured } = plans[head];
    const named = Object.fromEntries(Object.keys(coloured).filter((key) => parts[key] === from[key]).map((key) => [key, parts[coloured[key].id]]));
    return { parts, given: { ...worn(parts), ...named }, chosen: [] };
  }

  /** Lets go of what is in the way of the part chosen last. Hair changes its cut before it goes. */
  function settle(all: Recipe, last?: string) {
    const { clashes, values } = plans[all.head];
    for (let rule; (rule = clashes.find((c) => breaks(all, c)));) {
      const key = Object.keys(rule).find((k) => k !== last)!;
      const fits = (v: string) => !clashes.some((c) => key in c && breaks({ ...all, [key]: v }, c));
      const others = key === "hair" ? [...values[key].filter(Boolean), ""] : values[key];
      all = { ...all, [key]: others.find(fits) ?? "" };
    }
    return all;
  }
  /** A colour somebody gave to a part goes on to the one that takes its place. */
  const handOn = ({ parts, given }: Pick<Chosen, "parts" | "given">, to: Recipe) => Object.fromEntries(Object.entries(given).map(([key, part]) => {
    const group = Object.values(plans).find((p) => key in p.coloured)!.coloured[key].id;
    return [key, part === parts[group] ? to[group] : part];
  }));
  /** Another head shows its own looks, except for the skin and what was chosen by hand. A beard does not go from a man to a woman. */
  function changeHead(look: Look, head: string): Look {
    const wish = look.wish ?? look, { parts: wished, chosen } = wish, back = head === wished.head;
    const shaved = heads[head].woman && !heads[wished.head].woman;
    const kept = Object.fromEntries(["skin", ...chosen.filter((key) => !shaved || !key.startsWith("beard"))].map((key) => [key, wished[key]]));
    const parts = settle(fitting(head, back ? wished : kept));
    return { parts, given: { ...(!back && worn(parts)), ...handOn(wish, parts) }, chosen, wish };
  }
  function change(look: Look, key: string, value: string): Look {
    const { coloured } = planOf(look), group = coloured[key]?.id;
    if (value === look.parts[key] && (!group || look.given[key] === look.parts[group])) return look;
    if (key === "head") return changeHead(look, value);
    const next = { ...look.parts, [key]: value };
    if (key === "hair" && partOf(look, "hat")?.hidesHair) next.hat = "";
    const parts = settle(next, key), given = group ? { ...look.given, [key]: look.parts[group] } : look.given, chosen = [...new Set([...look.chosen, key])];
    if (!look.wish) return { parts, given, chosen };
    const wished = { ...look.wish.parts, ...Object.fromEntries(Object.entries(parts).filter(([k, v]) => v !== look.parts[k])) };
    return { parts, given, chosen, wish: { chosen, parts: wished, given: { ...look.wish.given, ...handOn({ parts, given }, wished) } } };
  }
  /** A figure by chance that looks different from the one there is. It keeps the head. */
  function roll(before: Look, random = Math.random): Look {
    const { head } = before.parts, { values, coloured, dice, clashes } = plans[head];
    const draw = (key: string) => {
      const all = Object.entries(dice.weights[key]);
      let left = random() * all.reduce((sum, [, weight]) => sum + weight, 0);
      return (all.find(([, weight]) => (left -= weight) < 0) ?? all[0])[0];
    };
    for (;;) {
      const parts: Recipe = Object.fromEntries(Object.keys(values).map((key) => [key, key === "head" ? head : draw(key)])), look: Look = { parts, given: {}, chosen: [] };
      for (const [key, g] of Object.entries(coloured)) {
        const own = partOf(look, g.id)?.ownColours;
        if (own) look.parts[key] = own[Math.floor(random() * own.length)];
      }
      if (![...dice.rules, ...clashes].some((rule) => breaks(look.parts, rule)) && appearance(look) !== appearance(before)) return look;
    }
  }

  const hairOf = (look: Look) => planOf(look).palettes.hair[look.parts.hairColour];
  function nameOf(look: Look, g: Group, value: string) {
    if (g.id === "head") return heads[value].name;
    if (!value) return g.none!;
    const { palettes, parts } = planOf(look);
    return g.id === "skin" ? palettes.skin[value].name : parts[g.id][value].name!;
  }
  /** The same figure when it is happy. Brows that came with the eyes change with them. */
  function happy(look: Look): Look {
    const { mouth } = look.parts;
    return { ...look, parts: { ...look.parts, eyes: "happy-closed", mouth: HAPPY_MOUTHS.includes(mouth) ? mouth : "cheer" } };
  }
  return {
    start, change, roll, happy, recipe, appearance, colourOf, nameOf, hairOf,
    order(look: Look): Order {
      const { coloured, palettes } = planOf(look), hair = hairOf(look).hex;
      const colours = Object.values(coloured).map((g) => [g.id, palettes[g.colour!.palette][colourOf(look, g.colour!.key)]?.hex ?? hair]);
      const seen: Record<string, string> = { ...Object.fromEntries(colours), brows: hair };
      if (partOf(look, "eyes")?.irisDrawn === look.parts.eyeColour) seen.eyes = "";
      const swapped = partOf(look, "beard")?.colourSwap?.[look.parts.beardColour || look.parts.hairColour];
      if (swapped) seen.beard = palettes.hair[swapped].hex;
      return { parts: look.parts, colours: seen, skin: palettes.skin[look.parts.skin] as Skin };
    },
    /** What there is to choose from for the head of a figure. */
    kinds: (look: Look) => planOf(look).kinds,
    /** What the tile of a group shows of the figure. */
    cutOf(look: Look, group: string): Cut {
      const { cuts, cutsByPlace } = heads[look.parts.head];
      return cutsByPlace[partOf(look, group)?.place ?? ""] ?? cuts[group];
    },
    portraitCut: (look: Look) => heads[look.parts.head].portrait,
    swatch: (look: Look, g: Group, value: string) => planOf(look).palettes[g.colour?.palette ?? g.id][value],
    describe: (look: Look) => planOf(look).kinds.filter((g) => look.parts[g.id]).map((g) => `${g.title}: ${nameOf(look, g, look.parts[g.id])}`).join(", "),
  };
}
