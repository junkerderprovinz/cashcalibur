import { createSignal, onCleanup } from "solid-js";
import { send } from "./state.ts";
import { ask, type Refused } from "./wire.ts";

/** What the bank wants next while somebody signs in. `nr` ties an answer to its question. */
export type Question = { id: string; nr: number } & (
  | { step: "working" }
  | { step: "method"; methods: { id: string; name: string }[] }
  | { step: "device"; devices: string[] }
  | { step: "confirm"; text: string; button: boolean }
  | { step: "tan"; text: string; picture?: string; flicker?: string; wrong: boolean }
  | { step: "done"; name: string });
/** These go on by themselves, so the page only has to wait. */
const waits = (q: Question) => q.step === "working" || (q.step === "confirm" && !q.button);
const PAUSE = 2000;

/** Signs in at a bank by FinTS and follows it step by step. It ends when the window closes. */
export function useSignIn(done: (name: string) => void, failed: (code: string) => void) {
  const [question, setQuestion] = createSignal<Question>();
  let open = "";
  /** Goes up with every stop, so an answer that comes later is known to be for nobody. */
  let run = 0;
  // The server refuses this when the sign-in has already ended by itself.
  const end = (id: string) => ask("DELETE", `fints/${id}`).catch(() => {});
  const stop = () => {
    run++;
    if (open) end(open);
    open = "";
    setQuestion();
  };
  onCleanup(stop);

  /** Asks again after a break in the connection, which a phone has while the app of the bank is in front. */
  async function next(q: Question, answer?: string): Promise<Question> {
    for (;;) {
      try {
        return await send<Question>(`fints/${q.id}`, { nr: q.nr, answer });
      } catch (e) {
        if ((e as Refused).code !== "offline" || open !== q.id) throw e;
        await new Promise((go) => setTimeout(go, PAUSE));
      }
    }
  }
  async function follow(coming: Promise<Question>, id?: string) {
    const mine = run;
    try {
      let q = await coming;
      if (mine !== run && !id) return void end(q.id);
      if (id && open !== id) return;
      open = q.id;
      for (setQuestion(q); waits(q); ) {
        q = await next(q);
        if (open !== q.id) return;
        if (q.nr !== question()?.nr) setQuestion(q);
      }
      if (q.step !== "done") return;
      open = "";
      done(q.name);
    } catch (e) {
      if (mine !== run || (id && open !== id)) return;
      open = "";
      setQuestion();
      failed((e as Refused).code);
    }
  }
  return {
    question, stop,
    start: (body: object) => follow(send<Question>("fints", body)),
    answer: (text: string) => {
      const q = question()!;
      setQuestion({ id: q.id, nr: q.nr, step: "working" });
      return follow(next(q, text), q.id);
    },
  };
}
