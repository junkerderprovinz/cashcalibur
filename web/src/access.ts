import { createSignInApi } from "@glimstone/core";
import { sentence } from "./refusals.ts";
import { set, state, sync } from "./state.ts";
import { ask, type Refused } from "./wire.ts";

/** Sends a request and leads to the sign-in once the session behind it is gone. */
async function send(input: RequestInfo | URL, init?: RequestInit) {
  const answer = await fetch(input, init);
  if (answer.status === 401 && (await answer.clone().json().catch(() => ({}))).error === "signInFirst") set({ stage: "locked" });
  return answer;
}
export const signIn = createSignInApi({ fetch: send });
/** The codes that open the encrypted data are asked for like those of the second factor, only elsewhere, so the question for the password comes along. */
export const keyCodes = createSignInApi({ fetch: (input, init) => send(String(input).endsWith("/me/totp/codes") ? "/api/encryption/codes" : input, init) });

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
