import type { Recipe } from "./figure.ts";
import { figure } from "./figure-heads.ts";
import { studio } from "./figure-studio.ts";

/** The largest place for it is 240 px wide, on a dense screen twice that. */
const WIDTH = 512;

async function draw(recipe: Recipe) {
  const maker = studio(() => undefined, () => {});
  const picture = await maker.keep(figure.happy(figure.start(recipe)), WIDTH);
  maker.close();
  if (!picture) last = undefined;
  return picture;
}
let last: { of: string; picture: Promise<string | undefined> } | undefined;
/** The address of the picture on which a figure is happy, or nothing if a part of it could not be fetched. */
export function happyPicture(recipe: Recipe) {
  const of = JSON.stringify(recipe);
  if (last?.of !== of) last = { of, picture: draw(recipe) };
  return last.picture;
}
