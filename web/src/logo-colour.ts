import { DEFAULT_ACCENT, oklch } from "@glimstone/core";

/** The three golds of the rim and the rays. The sword uses others and stays golden. */
export const GOLDS = ["#e5bb58", "#d19c3e", "#ba8330"];

/** The channels of an OKLCH colour as light, below 0 or above 1 where a screen cannot show it. */
function channels(l: number, c: number, h: number) {
  const a = c * Math.cos((h * Math.PI) / 180), b = c * Math.sin((h * Math.PI) / 180);
  const [x, y, z] = [l + 0.3963377774 * a + 0.2158037573 * b, l - 0.1055613458 * a - 0.0638541728 * b, l - 0.0894841775 * a - 1.291485548 * b].map((v) => v ** 3);
  return [4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z, -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z, -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z];
}
const byte = (v: number) => Math.round(255 * Math.min(1, Math.max(0, v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055))).toString(16).padStart(2, "0");

/** One of the golds in the hue of `accent`. The steps in lightness between the golds stay the same. */
export function tint(gold: string, accent: string) {
  const from = oklch(gold), to = oklch(accent), l = from.l + (to.l - 0.86) * 0.25;
  let c = Math.min(from.c * to.c * 6.5, 0.2);
  while (c > 0 && channels(l, c, to.h).some((v) => v < -0.001 || v > 1.001)) c -= 0.004;
  return `#${channels(l, Math.max(0, c), to.h).map(byte).join("")}`;
}
/** The logo with its rim and rays in the accent colour. */
export const inAccent = (svg: string, accent: string) => (accent.toLowerCase() === DEFAULT_ACCENT.toLowerCase() ? svg : GOLDS.reduce((s, gold) => s.replaceAll(gold, tint(gold, accent)), svg));
