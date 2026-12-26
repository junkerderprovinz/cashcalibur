import type { Cut, Head, Order } from "./figure.ts";
import { painter, viewOf } from "./figure-paint.ts";

/** One picture to draw. One that is `kept` comes back as a file, every other one ready to be shown. */
export interface Job { id: number; order: Order; cut: Cut; width: number; kept?: boolean }
export interface Drawn { id: number; picture?: ImageBitmap | Blob }

let brush: ReturnType<typeof painter>;

async function load(name: string, small: boolean, [x, y, w, h]: number[]) {
  const answer = await fetch(`/figure/${small ? "small/" : ""}${name}.webp`);
  if (!answer.ok) throw new Error(name);
  return createImageBitmap(await answer.blob(), x, y, w, h);
}
async function draw({ id, order, cut, width, kept }: Job) {
  try {
    const canvas = await brush.paint(order, viewOf(cut, width));
    if (kept) return postMessage({ id, picture: await canvas.convertToBlob({ type: "image/webp", quality: 0.9 }) });
    const picture = canvas.transferToImageBitmap();
    postMessage({ id, picture }, { transfer: [picture] });
  } catch {
    postMessage({ id });
  }
}
/** The heads come first, then the jobs. */
onmessage = ({ data }: MessageEvent<Record<string, Head> | Job>) => {
  if ("order" in data) void draw(data as Job);
  else brush = painter(data, load);
};
