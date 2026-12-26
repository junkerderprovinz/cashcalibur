import { SIZE, SMALL, type Cut, type FigureData, type Head, type Order, type Part, type Press, type Skin } from "./figure.ts";

/** A square cut out of the figure. The figure is `n` pixels wide, the cut starts at `x` and `y` and is `w` wide. */
export interface View { x: number; y: number; n: number; w: number; key: string }
export function viewOf([x, y, side]: Cut, w: number): View {
  const n = Math.round(w / side);
  return { x: Math.round(x * n), y: Math.round(y * n), n, w, key: [x, y, side, w].join() };
}
/** Fetches a picture and cuts it down to its box. */
export type Load = (name: string, small: boolean, box: [x: number, y: number, w: number, h: number]) => Promise<ImageBitmap>;

type Pen = OffscreenCanvasRenderingContext2D;
interface Layer { image: OffscreenCanvas | ImageBitmap; x: number; y: number; pen?: Pen }
interface Source extends Layer { n: number }

function surface(w: number, h = w) {
  const pen = new OffscreenCanvas(w, h).getContext("2d", { willReadFrequently: true })!;
  pen.imageSmoothingQuality = "high";
  return pen;
}

/** Keeps the latest things made, counted in pixels, and hands out the same one while it is still being made. */
function stock<T extends { image: { width: number; height: number } }>(room: number) {
  interface Entry { wanted: Promise<T | null>; used: number; size?: number; image?: T["image"] }
  const kept = new Map<string, Entry>();
  let full = 0;
  const begin = (key: string, wanted: Promise<T | null>) => {
    const entry: Entry = { wanted, used: 0 };
    wanted.then((thing) => {
      entry.image = thing?.image;
      full += entry.size = thing ? thing.image.width * thing.image.height : 0;
    }, () => kept.delete(key));
    return entry;
  };
  return {
    get(key: string, now: number, make: () => Promise<T | null>) {
      const entry = kept.get(key) ?? begin(key, make());
      entry.used = now;
      // The map keeps the order in which things were used last.
      kept.delete(key);
      kept.set(key, entry);
      return entry.wanted;
    },
    /** Throws away the oldest ones, but nothing a picture begun at `since` or later may still need. */
    tidy(since: number) {
      for (const [key, { used, size, image }] of kept) {
        if (full <= room || used >= since) break;
        if (size === undefined) continue;
        kept.delete(key);
        full -= size;
        if (image && "close" in image) (image as ImageBitmap).close();
      }
    },
  };
}

const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
/** Grey 0.5 is the colour itself, darker greys lead into its shade and lighter ones towards white. Very dark colours get more gloss, so they keep their shape on a dark ground. */
function ramp(hex: string) {
  const c = channels(hex), light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2], dark = Math.max(0, 1 - light / 0.3);
  const gloss = 0.16 + 0.34 * light + 0.2 * dark, depth = (1.12 - 0.35 * light) * (1 - 0.45 * dark), max = Math.max(...c);
  return c.map((k) => Uint8ClampedArray.from({ length: 256 }, (_, i) => {
    const r = i / 127.5;
    return 255 * (r <= 1 ? k * r ** (depth * (1 + 0.95 * (1 - k / max))) : k + (1 - k) * gloss * (r - 1));
  }));
}

/** Skin keeps its blush: every pixel moves by the ratio between the light curve and the chosen one. */
export function tan(pixels: Uint8ClampedArray, { depth, tone = [1, 1, 1] }: Skin, { light, dark }: FigureData["skinCurves"]) {
  if (!depth) return;
  const factor = new Float32Array(768);
  for (let i = 0; i < 256; i++) for (let j = 0; j < 3; j++) factor[i * 3 + j] = (Math.max(dark[i][j], 1) / Math.max(light[i][j], 1)) ** depth * tone[j];
  for (let i = 0; i < pixels.length; i += 4) if (pixels[i + 3]) {
    const grey = Math.round(0.299 * pixels[i] + 0.587 * pixels[i + 1] + 0.114 * pixels[i + 2]) * 3;
    for (let j = 0; j < 3; j++) pixels[i + j] *= factor[grey + j];
  }
}

function put(on: Pen, layer: Layer | null, how: GlobalCompositeOperation = "source-over") {
  on.globalCompositeOperation = how;
  if (layer) on.drawImage(layer.image, layer.x, layer.y);
  else if (how === "destination-in") on.clearRect(0, 0, on.canvas.width, on.canvas.height);
  on.globalCompositeOperation = "source-over";
}

/** Beside the hat, hair starts at the brim with no width and swells to its full width further down. */
function squeeze(pen: Pen, { image, x, y }: Layer, press: Press, view: View) {
  const { n } = view, left = Math.round(press.left * n), right = Math.round(press.right * n), height = press.height * n;
  const width = (at: number, edge: number) => { const q = Math.min(1, Math.max(0, (at - edge * n) / height)); return Math.sqrt(1 - (1 - q) ** 2); };
  const pull = (sx: number, sy: number, sw: number, sh: number, dx: number, dy: number, dw: number, dh: number) => pen.drawImage(image, sx - x, sy - y, sw, sh, dx - 2 * view.x, dy - 2 * view.y, dw, dh);
  pull(left, 0, right - left, n, 2 * left, 0, 2 * (right - left), 2 * n);
  for (let row = 2 * view.y; row < 2 * (view.y + view.w); row++) {
    const at = row / 2, a = width(at, press.leftEdge), b = width(at, press.rightEdge);
    if (a) pull(0, at, left, 0.5, 2 * (left - left * a), row, 2 * left * a, 1);
    if (b) pull(right, at, n - right, 0.5, 2 * right, row, 2 * (n - right) * b, 1);
  }
}

/** Every field of a part that names a picture. */
const PICTURES = ["image", "back", "back2", "second", "shadow", "front", "skin", "temples", "iris", "shine", "hairMask", "hairShadow", "hairWindow", "closeMask", "overMask", "bandHair", "bandShadow", "bodyMask"] as const;

export function painter(heads: Record<string, Head>, load: Load) {
  const layers: FigureData["layers"] = Object.assign({}, ...Object.values(heads).map((head) => head.data.layers));
  const sources = stock<Source>(10e6), made = stock<Layer>(16e6);
  /** Pictures are drawn side by side, since most of the time goes into waiting for files. These are the ones not finished, by the number they began with. */
  const under = new Set<number>();
  let count = 0;

  function source(name: string, little: boolean) {
    const [x, y, w, h, own] = layers[name];
    if (own || !little) return sources.get(name, count, async () => ({ image: await load(name, false, [x, y, w, h]), x, y, n: own ?? SIZE }));
    const f = SMALL / SIZE, l = Math.max(0, Math.floor(x * f) - 2), t = Math.max(0, Math.floor(y * f) - 2);
    const box: [number, number, number, number] = [l, t, Math.min(SMALL, Math.ceil((x + w) * f) + 2) - l, Math.min(SMALL, Math.ceil((y + h) * f) + 2) - t];
    return sources.get(`small/${name}`, count, async () => ({ image: await load(name, true, box), x: l, y: t, n: SMALL }));
  }
  const plain = (name: string, view: View) => made.get(`${name}|${view.key}`, count, async () => {
    const from = (await source(name, view.n <= SMALL))!, f = view.n / from.n;
    const x = from.x * f - view.x, y = from.y * f - view.y, w = from.image.width * f, h = from.image.height * f;
    const l = Math.max(0, Math.floor(x)), t = Math.max(0, Math.floor(y)), r = Math.min(view.w, Math.ceil(x + w)), b = Math.min(view.w, Math.ceil(y + h));
    if (r <= l || b <= t) return null;
    const pen = surface(r - l, b - t);
    pen.drawImage(from.image, x - l, y - t, w, h);
    return { image: pen.canvas, pen, x: l, y: t };
  });
  const tinted = (name: string, hex: string | undefined, view: View) => (!hex ? plain(name, view) : made.get(`${name}${hex}|${view.key}`, count, async () => {
    const from = await plain(name, view);
    if (!from) return null;
    const { width, height } = from.image, all = from.pen!.getImageData(0, 0, width, height), p = all.data, [r, g, b] = ramp(hex);
    for (let i = 0; i < p.length; i += 4) if (p[i + 3]) { const grey = p[i]; p[i] = r[grey]; p[i + 1] = g[grey]; p[i + 2] = b[grey]; }
    const pen = surface(width, height);
    pen.putImageData(all, 0, 0);
    return { image: pen.canvas, x: from.x, y: from.y };
  }));

  /** Hair as it lies below a hat. `worn` is the view of the hat, which may sit a little off its place. */
  const underHat = (name: string, hex: string | undefined, hat: Part | undefined, close: boolean | undefined, worn: View, view: View) => (!hat?.hairShadow ? tinted(name, hex, view) : made.get([name, hex, hat.hairMask, hat.hairShadow, close && hat.closeMask, worn.key, view.key].join("|"), count, async () => {
    const pen = surface(view.w);
    if (hat.hairMask) {
      // Drawn at double size, because the pulled in rows would show steps along the rounded edge.
      const wide = surface(2 * view.w), hair = await tinted(name, hex, viewOf([0, 0, 1], view.n));
      if (hair) squeeze(wide, hair, hat.press!, view);
      pen.drawImage(wide.canvas, 0, 0, view.w, view.w);
      put(pen, await plain(hat.hairMask, view), "destination-in");
    } else put(pen, await tinted(name, hex, view));
    if (close && hat.closeMask) put(pen, await plain(hat.closeMask, view), "destination-in");
    put(pen, await plain(hat.hairShadow!, worn), "source-atop");
    return { image: pen.canvas, x: 0, y: 0 };
  }));

  const bodyOf = ({ body, skinCurves }: FigureData, eyes: Part, brows: Part, mouth: Part, face: Part | undefined, skin: Skin, view: View) => {
    const skins = [eyes.skin, mouth.skin, brows.skin].filter((name) => name !== undefined), fronts = [eyes.front, mouth.front].filter((name) => name !== undefined);
    const mark = face?.palette || face?.fixedColour ? undefined : face?.image;
    return made.get([body, ...skins, ...fronts, mark, skin.depth, skin.tone, view.key].join("|"), count, async () => {
      const pen = surface(view.w);
      put(pen, await plain(body, view));
      for (const name of skins) put(pen, await plain(name, view), "source-atop");
      if (mark && face!.beforeSkin) put(pen, await plain(mark, view), "source-atop");
      const all = pen.getImageData(0, 0, view.w, view.w);
      tan(all.data, skin, skinCurves);
      pen.putImageData(all, 0, 0);
      if (mark && !face!.beforeSkin) put(pen, await plain(mark, view), "source-atop");
      for (const name of fronts) put(pen, await plain(name, view));
      return { image: pen.canvas, x: 0, y: 0 };
    });
  };

  /** The hair that is really seen: none below a hijab, a cut that fits below any other hat, and the hair itself below things that lie on it. */
  function hairOf(cuts: Record<string, Part>, id: string, hat: Part | undefined): Part | undefined {
    if (hat?.hidesHair) return;
    const hair = cuts[id];
    return hair && hat && !hat.open ? cuts[hat.hairSwap?.[id] ?? hair.underHat ?? id] : hair;
  }
  /** A few hats sit a little higher or further back on certain hair. */
  function wornOn(hair: string, hat: Part | undefined, view: View): View {
    const [x, y] = (hat?.shift?.[hair] ?? [0, 0]).map((by) => Math.round((by * view.n) / SIZE));
    return x || y ? { ...view, x: view.x - x, y: view.y - y, key: [view.key, x, y].join() } : view;
  }

  async function draw({ parts: chosen, colours, skin }: Order, view: View) {
    const { data } = heads[chosen.head], { parts } = data;
    const one = (group: string): Part | undefined => parts[group]?.[chosen[group]], colour = (group: string, part: Part) => part.fixedColour ?? (part.palette && colours[group]);
    const hat = one("hat"), top = one("top")!, eyes = one("eyes")!, mouth = one("mouth")!, face = one("face"), jewellery = one("jewellery"), glasses = one("glasses"), beard = one("beard");
    const hair = hairOf(parts.hair, chosen.hair, hat), brows = parts.brows[chosen.brows || eyes.brows || "soft"];
    const worn = wornOn(chosen.hair, hat, view), hairLayer = (name: string, hex?: string) => underHat(name, hex, hat, hair!.close, worn, view);
    const named = [hat, top, eyes, mouth, face, jewellery, glasses, beard, hair, brows].flatMap((part) => PICTURES.map((field) => part?.[field])).filter((name) => name !== undefined);
    await Promise.all([data.body, ...named].map((name) => source(name, view.n <= SMALL)));

    const all = surface(view.w), front = surface(view.w);
    const behind = async (group: string, part: Part | undefined) => {
      if (part?.back) put(all, await tinted(part.back, colour(group, part), view));
      if (part?.back2) put(all, await tinted(part.back2, part.secondColour, view));
    };
    await behind("hat", hat);
    if (hair?.back) put(all, await hairLayer(hair.back, colours.hair));
    await behind("top", top);

    // The body and everything on it are one group, so shadows never fall on the hair behind it.
    put(front, await bodyOf(data, eyes, brows, mouth, face, skin, view));
    if (eyes.iris && colours.eyes) {
      put(front, await tinted(eyes.iris, colours.eyes, view));
      put(front, await plain(eyes.shine!, view));
    }
    for (const part of [top, hat]) if (part?.bodyMask) put(front, await plain(part.bodyMask, view), "destination-in");
    const lay = async (group: string, part: Part | undefined, at = view) => {
      if (part?.shadow) put(front, await plain(part.shadow, at), "source-atop");
      if (part?.image) put(front, await tinted(part.image, colour(group, part), at));
      if (part?.second) put(front, await tinted(part.second, part.secondColour, at));
    };
    const free = (part: Part | undefined, side: 0 | 1) => part?.earsFree?.[side] ?? true;
    const overCollar = jewellery?.place === "neck" && top.neckFree;
    if (jewellery?.place !== "ear" && !overCollar && !(jewellery?.place === "earTop" && !free(hat, 0))) await lay("jewellery", jewellery);
    await lay("brows", brows);
    await lay("top", top);
    if (overCollar) await lay("jewellery", jewellery);
    if (face?.palette || face?.fixedColour) await lay("face", face);
    if (beard?.thin) front.globalAlpha = Math.min(1, beard.thin + (1 - beard.thin) * 2 * Math.max(0, skin.depth));
    await lay("beard", beard);
    front.globalAlpha = 1;
    if (beard && mouth.overBeard) put(front, await plain(mouth.front!, view));
    if (glasses?.shadow) put(front, await plain(glasses.shadow, view), "source-atop");
    if (glasses?.temples) put(front, await tinted(glasses.temples, colours.glasses, view));
    if (hair) {
      put(front, await hairLayer(hair.shadow!), "source-atop");
      put(front, await hairLayer(hair.image!, colours.hair));
    }
    if (jewellery?.place === "ear") {
      // An earring hangs in front of the hair, but only on an ear whose lobe is free.
      const ring = await tinted(jewellery.image!, colour("jewellery", jewellery), view), middle = Math.round(view.n * 0.55) - view.x;
      for (const [side, l, r] of [[0, 0, middle], [1, middle, view.w]] as const) if (ring && r > l && free(hair, side) && free(hat, side)) {
        front.save(); front.beginPath(); front.rect(l, 0, r - l, view.w); front.clip(); put(front, ring); front.restore();
      }
    }
    if (glasses) {
      put(front, await tinted(glasses.image!, colours.glasses, view));
      if (glasses.second) put(front, await tinted(glasses.second, glasses.secondColour, view));
    }
    if (hair && !hair.bald && hat?.hairWindow) put(front, await tinted(hat.hairWindow, colours.hair, view));
    await lay("hat", hat, worn);
    if (hat?.band && hair?.bandHair) {
      const shade = surface(view.w);
      put(shade, await plain(hair.bandShadow!, view));
      put(shade, await plain(hat.image!, view), "destination-in");
      put(front, { image: shade.canvas, x: 0, y: 0 });
      put(front, await tinted(hair.bandHair, colours.hair, view));
    }
    if (hair?.full && hat?.overMask) {
      const over = surface(view.w);
      put(over, await tinted(hair.image!, colours.hair, view));
      put(over, await plain(hat.overMask, view), "destination-in");
      put(front, { image: over.canvas, x: 0, y: 0 });
    }
    put(all, { image: front.canvas, x: 0, y: 0 });
    return all.canvas;
  }

  return {
    async paint(order: Order, view: View) {
      const mine = ++count;
      under.add(mine);
      try {
        return await draw(order, view);
      } finally {
        under.delete(mine);
        const since = Math.min(...under, count + 1);
        sources.tidy(since);
        made.tidy(since);
      }
    },
  };
}
