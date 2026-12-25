import { createSignInApi } from "@glimstone/core";
import { sentence } from "./refusals.ts";
import { forget, set, state, sync } from "./state.ts";
import { Refused, ask, reach } from "./wire.ts";

const LONG = 90;
/** Sends a request and follows what its refusal says about the whole page. */
async function send(input: RequestInfo | URL, init?: RequestInit) {
  const answer = await reach(input, init);
  if (answer.ok) return answer;
  const { error, retryAfter } = await answer.clone().json().catch(() => ({}));
  if (error === "signInFirst") set({ stage: "locked" });
  // The password was removed on another device while this page asked for it.
  if (error === "setPasswordFirst" && state.stage === "locked") { forget(); void sync(); }
  if (error !== "throttled") return answer;
  const wait = retryAfter < LONG ? { error, retryAfter: Math.max(2, retryAfter) } : { error: "throttledLong", retryAfter: Math.ceil(retryAfter / 60) };
  return Response.json(wait, { status: answer.status });
}
export const signIn = createSignInApi({ fetch: send });
/** The question for the password on behalf of requests outside the sign-in. It opens by itself on a refusal, so an old sign-in has to look like one. */
export const question = createSignInApi({
  fetch: async (input, init) => {
    const answer = await send(input, init);
    const { fresh } = await answer.clone().json().catch(() => ({}));
    return fresh === false ? Response.json({ error: "signInAgain", askPassword: true }, { status: 403 }) : answer;
  },
});
/** Runs a request that needs a fresh sign-in, and once more after the question for the password. Resolves to nothing when somebody closes it. */
export async function confirmed<T>(run: () => Promise<T>): Promise<T | undefined> {
  try {
    return await run();
  } catch (e) {
    if (!(e as Refused).askPassword) throw e;
  }
  const said = await question.me();
  if (said.ok) return run();
  if (!said.askPassword) throw new Refused(said.error);
}

/** Signs this device out. Resolves to whether the server knows about it. */
export async function signOut() {
  const { ok } = await signIn.logout();
  forget();
  set({ stage: "loading" });
  void sync();
  return ok;
}

const STEP = 500;
const LONGEST = 120_000;
const nap = (ms: number) => new Promise((done) => setTimeout(done, ms));
/** Opens the data of a server that was moved, and waits until the app has taken over there. */
export async function unlock(secret: string): Promise<{ ok: true } | { error: string }> {
  try {
    await ask("POST", "start-secret", { secret });
  } catch (e) {
    return { error: sentence((e as Refused).code) };
  }
  for (let waited = 0; waited < LONGEST; waited += STEP) {
    await sync();
    if (state.stage !== "moved") return { ok: true };
    await nap(STEP);
  }
  return { error: sentence("offline") };
}
