import adult from "./figure-adult.json";
import child from "./figure-child.json";
import girl from "./figure-girl.json";
import olderWoman from "./figure-older-woman.json";
import older from "./figure-older.json";
import woman from "./figure-woman.json";
import { figures, type Cut, type FigureData, type Head } from "./figure.ts";
import { language, t } from "./i18n.ts";
import { FIGURE } from "./languages/figure.ts";

const WORDS = ["name", "title", "word", "none"];
/** The files hold their names in German. */
const dataOf = (json: unknown): FigureData => (language === "de" ? json : JSON.parse(JSON.stringify(json), (key, value) => (WORDS.includes(key) ? (FIGURE[value] ?? value) : value))) as FigureData;
/** The tiles that show a head whole, all from the same distance so they can be told apart. */
const HEAD: Cut = [0.02, 0.04, 0.96];

/** Every grown-up head has the same shape, and so has every child's. */
const GROWN_UP: Omit<Head, "name" | "data"> = {
  portrait: [0, 0, 1],
  cuts: { head: HEAD, skin: [0.17, 0.1, 0.64], eyes: [0.34, 0.23, 0.42], brows: [0.36, 0.19, 0.4], mouth: [0.35, 0.35, 0.38], hair: [0.1, 0.01, 0.8], beard: [0.24, 0.24, 0.54], glasses: [0.25, 0.17, 0.58], hat: [0.1, 0, 0.8], top: [0.17, 0.33, 0.67], face: [0.29, 0.22, 0.47], jewellery: [0.24, 0.24, 0.54] },
  cutsByPlace: { neck: [0.24, 0.48, 0.5], ear: [0.16, 0.28, 0.46], earTop: [0.16, 0.22, 0.46], face: [0.3, 0.3, 0.4] },
};
const CHILD: Omit<Head, "name" | "data"> = {
  // A child sits lower in its picture. This cut leaves out the empty part above it, so it fills a small tile as a grown-up does.
  portrait: [0.043, 0.086, 0.914],
  cuts: { head: HEAD, skin: [0.17, 0.17, 0.64], eyes: [0.33, 0.31, 0.42], brows: [0.35, 0.27, 0.4], mouth: [0.34, 0.43, 0.38], hair: [0.09, 0.09, 0.8], glasses: [0.24, 0.25, 0.58], hat: [0.09, 0.06, 0.8], top: [0.23, 0.44, 0.54], face: [0.28, 0.3, 0.47], jewellery: [0.23, 0.32, 0.54] },
  cutsByPlace: { neck: [0.29, 0.56, 0.4], ear: [0.14, 0.36, 0.46], earTop: [0.14, 0.3, 0.46], face: [0.29, 0.38, 0.4] },
};

/** Every head there is, in the order they are offered. */
export const heads: Record<string, Head> = {
  woman: { name: t("Woman"), woman: true, data: dataOf(woman), ...GROWN_UP },
  girl: { name: t("Girl"), woman: true, data: dataOf(girl), ...CHILD },
  "older-woman": { name: t("Older woman"), woman: true, data: dataOf(olderWoman), ...GROWN_UP },
  adult: { name: t("Man"), data: dataOf(adult), ...GROWN_UP },
  child: { name: t("Boy"), data: dataOf(child), ...CHILD },
  older: { name: t("Older man"), data: dataOf(older), ...GROWN_UP },
};
export const figure = figures(heads, t("Character"));
