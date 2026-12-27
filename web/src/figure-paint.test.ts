import { afterAll, beforeAll, expect, test, vi } from "vitest";
import { figure, heads } from "./figure-heads.ts";
import type { Skin } from "./figure.ts";
import { painter, tan, viewOf } from "./figure-paint.ts";

const { data } = heads.adult;
/** How far down each picture was put last. */
const down = new Map<string, number>();
/** How strongly each picture was put last. */
const strength = new Map<string, number>();
/** How wide each row left of the head was drawn last, by its place in the double sized drawing. */
const beside = new Map<number, number>();
/** A surface that keeps what was drawn on it, by the names of the pictures. */
class Surface {
  drawn: string[] = [];
  constructor(public width: number, public height: number) {}
  getContext() {
    const surface = this;
    return new Proxy({ canvas: surface, globalCompositeOperation: "source-over", globalAlpha: 1 } as Record<string, unknown>, {
      get: (pen, key) => {
        if (key in pen) return pen[key as string];
        if (key === "drawImage") return (from: Surface, _x: number, y: number, ...row: number[]) => { if (row[1] < 1 && row[2] < surface.width / 2) beside.set(row[3], row[4]); if (from.drawn.length === 1) { down.set(from.drawn[0], y); strength.set(from.drawn[0], pen.globalAlpha as number); } const how = pen.globalCompositeOperation === "source-over" ? "" : `${pen.globalCompositeOperation}:`; surface.drawn.push(...from.drawn.map((n) => how + n)); };
        if (key === "getImageData") return (_x: number, _y: number, w: number, h: number) => ({ data: new Uint8ClampedArray(w * h * 4), drawn: [...surface.drawn] });
        if (key === "putImageData") return (from: { drawn: string[] }) => { surface.drawn = from.drawn; };
        return () => {};
      },
    });
  }
}
beforeAll(() => vi.stubGlobal("OffscreenCanvas", Surface));
afterAll(() => vi.unstubAllGlobals());

const load = async (name: string, _small: boolean, box: number[]) => Object.assign(new Surface(box[2], box[3]), { drawn: [name] }) as unknown as ImageBitmap;
const wearing = (change: Record<string, string>) => figure.order(Object.entries(change).reduce((l, [k, v]) => figure.change(l, k, v), figure.start()));
const whole = viewOf([0, 0, 1], 64);
type Brush = ReturnType<typeof painter>;
const drawnBy = async (change: Record<string, string>, brush: Brush = painter(heads, load)) => ((await brush.paint(wearing(change), whole)) as unknown as Surface).drawn;
const inOrder = (drawn: string[], ...names: string[]) => {
  const at = names.map((n) => drawn.lastIndexOf(n));
  expect(at[0], names[0]).toBeGreaterThanOrEqual(0);
  expect(at).toEqual([...at].sort((a, b) => a - b));
};

test("an iris lies on the eye and its shine on top of the iris", async () => {
  inOrder(await drawnBy({ eyes: "round", eyeColour: "blue" }), "eyes-round-front", "eyes-round-iris", "eyes-round-shine");
});

test("eyes drawn in the chosen colour already get no iris", async () => {
  const drawn = await drawnBy({ eyes: "open", eyeColour: "dark-brown" });
  expect(drawn).toContain("eyes-open-front");
  expect(drawn).not.toContain("eyes-open-iris");
  expect(drawn).not.toContain("eyes-open-shine");
});

test("the skin of a brow lies on the body, also for the brow that comes with the eyes", async () => {
  const brush = painter(heads, load);
  expect(await drawnBy({ brows: "", eyes: "open" }, brush)).toContain("source-atop:brows-soft-skin");
  const bushy = await drawnBy({ brows: "bushy" }, brush);
  expect(bushy).toContain("source-atop:brows-bushy-skin");
  expect(bushy).not.toContain("source-atop:brows-soft-skin");
});

test("below a hat hair takes the cut that fits, below something open it stays", async () => {
  expect(await drawnBy({ hair: "curtains", hat: "beanie" })).toContain("hair-under-curtains");
  expect(await drawnBy({ hair: "curtains", hat: "trapper" })).toContain("hair-buzz");
  expect(await drawnBy({ hair: "curtains", hat: "crown" })).toContain("hair-curtains");
});

test("beside a crown hair has no width, above and below it swells", async () => {
  const press = data.parts.hat.crown.press!, at = (y: number) => beside.get(Math.round(2 * 768 * y)) ?? 0;
  beside.clear();
  await painter(heads, load).paint(wearing({ hair: "afro", hat: "crown" }), viewOf([0, 0, 1], 768));
  expect(at((press.leftTop! + press.leftEdge) / 2)).toBe(0);
  for (const [near, far] of [[press.leftTop! - 0.02, press.leftTop! - 0.1], [press.leftEdge + 0.02, press.leftEdge + 0.1]]) {
    expect(at(near)).toBeGreaterThan(0);
    expect(at(far)).toBeGreaterThan(at(near));
  }
});

test("a hat may ask for its own cut, also one that is open", async () => {
  expect(await drawnBy({ hair: "short-locs", hat: "headband" })).toContain("hair-band-short-locs");
  expect(await drawnBy({ head: "child", hair: "high-pigtails", hat: "crown" })).toContain(heads.child.data.parts.hair.pigtails.image);
});

test("no ear looks out from below cloth around the head", async () => {
  for (const [head, { data }] of Object.entries(heads)) for (const hat of ["hijab", "headscarf", "turban", "trapper"].filter((id) => id in data.parts.hat))
    expect(await drawnBy({ head, hat }), `${head} ${hat}`).toContain(`destination-in:${data.parts.hat[hat].bodyMask}`);
});

test("full hair comes over a hair band with a bow again", async () => {
  inOrder(await drawnBy({ hair: "bob", hat: "bow" }), "hat-bow", "hair-bob", "destination-in:hat-bow-over-mask");
  expect(await drawnBy({ hair: "buzz", hat: "bow" })).not.toContain("destination-in:hat-bow-over-mask");
});

test("the back of a hat lies behind the back of the hair", async () => {
  inOrder(await drawnBy({ hair: "long", hat: "headband" }), "hat-headband-back", "hair-long-back");
});

test("the hair behind the gap of a cap shows on everybody but the bald", async () => {
  inOrder(await drawnBy({ hair: "short", hat: "cap-backwards" }), "hat-cap-backwards-hair-window", "hat-cap-backwards");
  for (const hair of ["", "fringe-of-hair"]) expect(await drawnBy({ hair, hat: "cap-backwards" })).not.toContain("hat-cap-backwards-hair-window");
});

test("headphones press only hair that lies close", async () => {
  expect(await drawnBy({ hair: "short", hat: "headphones" })).toContain("destination-in:hat-headphones-close-mask");
  expect(await drawnBy({ hair: "bob", hat: "headphones" })).not.toContain("destination-in:hat-headphones-close-mask");
});

test("a kippah sits higher on an afro", async () => {
  const placed = async (hair: string) => {
    await painter(heads, load).paint(wearing({ hair, hat: "kippah" }), viewOf([0, 0, 1], 768));
    return down.get("hat-kippah")!;
  };
  expect(await placed("afro") - (await placed("short"))).toBe(data.parts.hat.kippah.shift!.afro[1]);
});

test("stubble is thinner on light skin, and nothing after it is", async () => {
  const thin = data.parts.beard.stubble.thin!;
  await drawnBy({ beard: "stubble", skin: "light" });
  expect(strength.get("beard-stubble")).toBe(thin);
  expect(strength.get("hair-short")).toBe(1);
  await drawnBy({ beard: "stubble", skin: "dark" });
  expect(strength.get("beard-stubble")).toBe(1);
  await drawnBy({ beard: "full", skin: "light" });
  expect(strength.get("beard-full")).toBe(1);
});

test("skin gets lighter below the one that is drawn and darker above it", () => {
  const { skin } = data.palettes, drawn = [243, 195, 160, 255];
  const brightness = (id: string) => {
    const pixel = Uint8ClampedArray.from(drawn);
    tan(pixel, skin[id] as Skin, data.skinCurves);
    return pixel[0] + pixel[1] + pixel[2];
  };
  const byDepth = Object.keys(skin).sort((a, b) => skin[a].depth! - skin[b].depth!).map(brightness);
  expect(byDepth).toEqual([...byDepth].sort((a, b) => b - a));
  expect(brightness("light")).toBe(243 + 195 + 160);
  expect(byDepth[0]).toBeGreaterThan(brightness("light"));
});

test("a small view asks for the small pictures", async () => {
  const asked: boolean[] = [];
  const brush = painter(heads, (name, small, box) => { asked.push(small); return load(name, small, box); });
  await brush.paint(figure.order(figure.start()), viewOf([0, 0, 1], 448));
  expect(asked).toContain(true);
  asked.length = 0;
  await brush.paint(figure.order(figure.start()), viewOf([0, 0, 1], 768));
  expect(asked).not.toContain(true);
});

test("pictures drawn side by side fetch what they share only once", async () => {
  const asked: string[] = [];
  const { paint } = painter(heads, (name, small, box) => { asked.push(name); return load(name, small, box); });
  const look = figure.start();
  await Promise.all(["short", "bob", "bun"].map((hair) => paint(figure.order(figure.change(look, "hair", hair)), viewOf([0, 0, 1], 64))));
  expect(asked).toEqual([...new Set(asked)]);
  expect(asked).toContain(data.parts.hair.bun.image);
});

test("a part that could not be fetched is asked for again", async () => {
  let away = true;
  const { paint } = painter(heads, async (...what) => { if (away) throw new TypeError("no network"); return load(...what); });
  const order = figure.order(figure.start());
  await expect(paint(order, whole)).rejects.toThrow();
  away = false;
  expect(((await paint(order, whole)) as unknown as Surface).drawn).toContain(data.body);
});

test("one brush draws every head from its own pictures", async () => {
  const brush = painter(heads, load), child = heads.child.data;
  const own = (drawn: string[]) => drawn.map((name) => name.split(":").at(-1)!).filter((name) => name in child.layers);
  const grownUp = await drawnBy({}, brush);
  expect(own(grownUp)).toEqual([]);
  const small = await drawnBy({ head: "child" }, brush);
  expect(small).toContain(child.body);
  expect(own(small)).toHaveLength(small.length);
  expect(await drawnBy({}, brush)).toEqual(grownUp);
});

test("only the pictures of the head that is drawn are fetched", async () => {
  const asked: string[] = [];
  const { paint } = painter(heads, (name, small, box) => { asked.push(name); return load(name, small, box); });
  await paint(wearing({ head: "child", hat: "propeller-cap" }), whole);
  expect(asked).toContain(heads.child.data.parts.hat["propeller-cap"].image);
  expect(asked.filter((name) => !(name in heads.child.data.layers))).toEqual([]);
});
