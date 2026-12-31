import { applyAccent, applyDensity, applyDisco, applyGlyphs, applyLayout, applyLight, applyMotion, applyOled, applyRainbow, applyShape, applyTone, applyToneStrength, DEFAULT_ACCENT, DEFAULT_DENSITY, DEFAULT_GLYPHS, DEFAULT_LAYOUT, DEFAULT_LIGHT, DEFAULT_SHAPE, DEFAULT_SIGN_IN_SCENE, DEFAULT_TONE_STRENGTH, RAINBOW, setLabelMode, type Density, type GlyphStyle, type LabelMode, type Layout, type Light, type Motion, type Shape, type SignInScene, type ToneStrength } from "@glimstone/core";
import { createSignal } from "solid-js";

export interface Look {
  theme: "system" | "light" | "dark"; oled: boolean; tone?: string; strength: ToneStrength;
  accent: string; colours: "off" | "on" | "reactive"; palette: string[]; rotate: boolean; disco: boolean;
  shape: Shape; light: Light; glyphs: GlyphStyle; layout: Layout; density: Density; labels: LabelMode; motion: Motion; signIn: SignInScene;
}
const KEY = "cashcalibur-look";
const DEFAULT: Look = {
  theme: "dark", oled: false, strength: DEFAULT_TONE_STRENGTH, accent: DEFAULT_ACCENT, colours: "off", palette: RAINBOW, rotate: false, disco: false,
  shape: DEFAULT_SHAPE, light: DEFAULT_LIGHT, glyphs: DEFAULT_GLYPHS, layout: DEFAULT_LAYOUT, density: DEFAULT_DENSITY, labels: "textGlyph", motion: "wild", signIn: DEFAULT_SIGN_IN_SCENE,
};
const [look, put] = createSignal<Look>({ ...DEFAULT, ...JSON.parse(localStorage.getItem(KEY) || "{}") });
/** How the app looks on this device. */
export { look };
/** Where the palette begins while it rotates, another place at every start. */
const seed = 1 + Math.floor(Math.random() * (RAINBOW.length - 1));

function apply() {
  const now = look();
  const root = document.documentElement;
  if (now.theme === "system") root.removeAttribute("data-theme");
  else root.setAttribute("data-theme", now.theme);
  applyOled(now.oled);
  applyTone(now.tone);
  applyToneStrength(now.strength);
  applyAccent(now.accent);
  applyShape(now.shape);
  applyLight(now.light);
  applyGlyphs(now.glyphs);
  applyLayout(now.layout);
  applyDensity(now.density);
  setLabelMode("buttons", now.labels);
  applyMotion(now.motion);
  applyRainbow({ on: now.colours !== "off", reactive: now.colours === "reactive", rotate: now.rotate, seed: now.rotate ? seed : 0, palette: now.palette });
  applyDisco(now.disco && now.colours !== "off");
}
export function setLook(patch: Partial<Look>) {
  put({ ...look(), ...patch });
  localStorage.setItem(KEY, JSON.stringify(look()));
  apply();
}
apply();
