import { createSignInApi, signInErrorText, type EncryptionKey, type SignInApi, type SignInFailure } from "@glimstone/core";
import { createSignal } from "solid-js";
import { REFUSED } from "./access-words.ts";
import { sentence } from "./refusals.ts";
import { enter, forget, set, state, sync } from "./state.ts";
import { Refused, ask, reach } from "./wire.ts";

const LONG = 90;
/** Says a long pause in minutes. */
const pause = (retryAfter: number) => (retryAfter < LONG ? { error: "throttled", retryAfter: Math.max(2, retryAfter) } : { error: "throttledLong", retryAfter: Math.ceil(retryAfter / 60) });
const [asksCode, setAsksCode] = createSignal(false);
const [typedCode, typeCode] = createSignal("");
/** Whether the question for the password wants a code of the second factor as well, and what was typed for it. */
export { asksCode, typedCode, typeCode };
function askFor(code: boolean) {
  typeCode("");
  setAsksCode(code);
}
/** The library answers the question with the password alone, so the code joins it on the way out. */
const withCode = (input: RequestInfo | URL, init?: RequestInit) => (asksCode() && String(input).endsWith("/me/confirm") ? { ...init, body: JSON.stringify({ ...JSON.parse(init!.body as string), code: typedCode().trim() }) } : init);
/** Sends a request and follows what its refusal says about the whole page. */
async function send(input: RequestInfo | URL, init?: RequestInit) {
  const answer = await reach(input, withCode(input, init));
  if (answer.ok) return answer;
  const { error, retryAfter, askCode } = await answer.clone().json().catch(() => ({}));
  if (error === "signInAgain") askFor(!!askCode);
  if (error === "signInFirst") set({ stage: "locked" });
  // The password was removed on another device while this page asked for it.
  if (error === "setPasswordFirst" && state.stage === "locked") { forget(); void sync(); }
  if (error !== "throttled") return answer;
  return Response.json(pause(retryAfter), { status: answer.status });
}
export const signIn = createSignInApi({ fetch: send });
/** The question for the password on behalf of requests outside the sign-in. It opens by itself on a refusal, so an old sign-in has to look like one. */
export const question = createSignInApi({
  fetch: async (input, init) => {
    const answer = await send(input, init);
    const { fresh, twoFactor } = await answer.clone().json().catch(() => ({}));
    if (fresh !== false) return answer;
    askFor(!!twoFactor);
    return Response.json({ error: "signInAgain", askPassword: true }, { status: 403 });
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
  if (said.error !== "reauthCancelled") throw new Refused(said.error);
}

export const newCodes = () => confirmed(() => ask<{ codes: string[] }>("POST", "encryption/codes")).then((made) => made?.codes);
/** `renewed` is when the key took over from another one. */
type Key = EncryptionKey & { renewed: string | null };
const lookAtKey = () => ask<Key>("GET", "encryption").catch(() => undefined);
/** The new password and the one before, for as long as the window that follows them is open. */
let changed: { password: string; old: string } | undefined;
/** Offers new codes for the key, where it can have any. */
export async function offerCodes() {
  const key = await lookAtKey();
  if (key?.sealed) set({ sheet: { kind: "codes", had: key.codes > 0, renewable: !!changed } });
  else forgetPasswords();
}
/** Has everything sealed with a new key and waits for the app, which is closed meanwhile. False if the old key is still the one, and nothing if it did not come to that. */
export async function renewKey(): Promise<boolean | undefined> {
  const [passwords, before] = [changed, await lookAtKey()];
  if (!passwords || !before || !(await confirmed(() => ask("POST", "encryption/renew", passwords)))) return;
  set({ sheet: null });
  for (await sync(); state.stage === "renewing"; await sync()) await nap(STEP);
  const now = state.stage === "ready" && await lookAtKey();
  if (!now) return;
  const done = now.renewed !== before.renewed;
  if (done) set({ sheet: { kind: "codes", had: false, renewed: true } });
  return done;
}
export const forgetPasswords = () => { changed = undefined; };
/** The sign-in as the settings use it. The codes of the key outlive a new password, and whoever knew the old one may have them too. */
export const ownSignIn: SignInApi = {
  ...signIn,
  async setPassword(input) {
    const said = await signIn.setPassword(input);
    if (said.ok && input.current !== undefined && state.person.owner) {
      changed = { password: input.next, old: input.current };
      void offerCodes();
    }
    return said;
  },
};

/** Whom an invitation is for, if it still counts. */
export const invitee = (code: string) => ask<{ name: string }>("POST", "invitation/look", { code }).then((said) => said.name, () => undefined);
/** Turns an invitation into access. `gone` means that the link does not count any more. */
export async function accept(code: string, password: string): Promise<{ ok: true; short: boolean } | { error: string; gone: boolean }> {
  try {
    const { short } = await ask<{ short?: boolean }>("POST", "invitation", { code, password });
    await enter();
    return { ok: true, short: !!short };
  } catch (e) {
    const no = e as Refused;
    return { error: no.code === "throttled" ? signInErrorText(REFUSED, pause(no.retryAfter) as SignInFailure) : sentence(no.code), gone: no.code === "invitation_gone" };
  }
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
