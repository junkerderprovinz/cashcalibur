import { figures, type FigureData, type Recipe } from "./figure.ts";
import parts from "./figure-parts.json";
import { studio } from "./figure-studio.ts";

const data = parts as unknown as FigureData;
const figure = figures(data);
/** The largest place for it is 240 px wide, on a dense screen twice that. */
const WIDTH = 512;

async function draw(recipe: Recipe) {
  const maker = studio(data, figure.order, () => undefined, () => {});
  const file = await maker.keep(figure.happy(figure.start(recipe)), WIDTH);
  maker.close();
  if (!file) last = undefined;
  return file && URL.createObjectURL(file);
}
let last: { of: string; picture: Promise<string | undefined> } | undefined;
/** The address of the picture on which a figure is happy, or nothing if a part of it could not be fetched. */
export function happyPicture(recipe: Recipe) {
  const of = JSON.stringify(recipe);
  if (last?.of !== of) last = { of, picture: draw(recipe) };
  return last.picture;
}
