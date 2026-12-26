import type { Cut, Look } from "./figure.ts";
import { figure, heads } from "./figure-heads.ts";
import type { Drawn, Job } from "./figure-worker.ts";

/** A picture somebody wants to see. `for` gets it, and never waits for two at a time. */
export interface Wish { for: object; look: Look; cut: Cut; width: number }

/** Enough to use the time in which files arrive, and few enough that a new figure is not kept waiting. */
const AT_ONCE = 4;

const urlOf = (file: Blob) => new Promise<string>((done) => { const reader = new FileReader(); reader.onload = () => done(reader.result as string); reader.readAsDataURL(file); });

/** Lets a worker draw. It always gets the most urgent picture next, so nothing waits behind a wish that is over. */
export function studio(next: (busy: (it: object) => boolean) => Wish | undefined, done: (wish: Wish, picture?: ImageBitmap) => void) {
  const worker = new Worker(new URL("./figure-worker.ts", import.meta.url), { type: "module" });
  worker.postMessage(heads);
  const under = new Map<number, { wish?: Wish; end: (picture?: ImageBitmap | Blob) => void }>();
  let count = 0, planned = 0;
  const send = (job: Omit<Job, "id">, end: (picture?: ImageBitmap | Blob) => void, wish?: Wish) => {
    under.set(++count, { wish, end });
    worker.postMessage({ id: count, ...job } satisfies Job);
  };
  const deal = () => {
    for (let open = [...under.values()].filter((u) => u.wish).length; open < AT_ONCE; open++) {
      const wish = next((it) => [...under.values()].some((u) => u.wish?.for === it));
      if (!wish) return;
      send({ order: figure.order(wish.look), cut: wish.cut, width: wish.width }, (picture) => done(wish, picture as ImageBitmap), wish);
    }
  };
  worker.onmessage = ({ data: { id, picture } }: MessageEvent<Drawn>) => {
    const { end } = under.get(id)!;
    under.delete(id);
    end(picture);
    deal();
  };
  return {
    plan() { planned ||= requestAnimationFrame(() => { planned = 0; deal(); }); },
    /** The picture of a person as a data URL, or nothing if a part of it could not be fetched. The server's policy allows no blob addresses for pictures. */
    keep: (look: Look, width: number) => new Promise<string | undefined>((end) => send({ order: figure.order(look), cut: figure.portraitCut(look), width, kept: true }, (file) => end(file && urlOf(file as Blob)))),
    close() { cancelAnimationFrame(planned); worker.terminate(); },
  };
}
