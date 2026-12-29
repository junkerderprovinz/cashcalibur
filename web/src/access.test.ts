import { signInErrorText } from "@glimstone/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { REFUSED } from "./access-words.ts";
import { answer, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
const { accept, asksCode, confirmed, forgetPasswords, offerCodes, ownSignIn, question, renewKey, signIn, typeCode, unlock } = await import("./access.ts");
const { forget, set, signOut, state, sync } = await import("./state.ts");
const { sentence } = await import("./refusals.ts");
const { ask } = await import("./wire.ts");

type Said = [status: number, body: object];
let asked: string[];
let sent: unknown[];
/** Lets the server say one thing after the other, the last one for good. */
function server(...said: Said[]) {
  asked = [];
  sent = [];
  vi.stubGlobal("fetch", async (url: string, init: RequestInit = {}) => {
    asked.push(`${init.method ?? "GET"} ${url}`);
    sent.push(init.body && JSON.parse(init.body as string));
    const [status, body] = said.length > 1 ? said.shift()! : said[0];
    return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
  });
}
beforeEach(() => { vi.useFakeTimers(); set({ stage: "ready", sheet: null }); });
afterEach(() => { vi.useRealTimers(); forget(); });

test("a session that was ended elsewhere leads to the sign-in", async () => {
  server([401, { error: "signInFirst" }]);
  const me = signIn.me();
  await vi.advanceTimersByTimeAsync(1000);
  await me;
  expect(state.stage).toBe("locked");
});

test("a session that was renewed meanwhile stays", async () => {
  server([401, { error: "signed_out" }], [200, answer()]);
  const synced = sync();
  await vi.advanceTimersByTimeAsync(1000);
  await synced;
  expect(state.stage).toBe("ready");
  server([401, { error: "signInFirst" }], [200, { signedIn: true }]);
  const me = signIn.me();
  await vi.advanceTimersByTimeAsync(1000);
  expect(await me).toMatchObject({ ok: true });
  expect(state.stage).toBe("ready");
});

test("a session stays while the answer to a new password takes its time", async () => {
  server([200, answer()]);
  await sync();
  let renewed = false;
  vi.stubGlobal("fetch", async (_: string, { method }: RequestInit = {}) => {
    if (method === "PUT") {
      await new Promise((go) => setTimeout(go, 2000));
      renewed = true;
      return Response.json({});
    }
    return renewed ? Response.json(answer()) : Response.json({ error: "signed_out" }, { status: 401 });
  });
  const changed = signIn.setPassword({ current: "geheim", next: "ganz neue Worte" });
  const synced = sync();
  await vi.advanceTimersByTimeAsync(3000);
  await Promise.all([changed, synced]);
  expect(state.stage).toBe("ready");
});

test("signing out forgets the bookings and leads to the sign-in", async () => {
  server([200, {}], [401, { error: "signed_out" }]);
  const out = signOut();
  await vi.advanceTimersByTimeAsync(1000);
  expect(await out).toBe(true);
  expect(asked.slice(0, 2)).toEqual(["POST /api/signin/v1/logout", "GET /api/state?since=0"]);
  expect(state.stage).toBe("locked");
});

test("a sign-in page left open goes away with the password", async () => {
  set({ stage: "locked" });
  server([409, { error: "setPasswordFirst" }], [503, {}]);
  await signIn.login("geheim");
  await vi.advanceTimersByTimeAsync(0);
  expect(asked.at(-1)).toBe("GET /api/state?since=0");
});

test.each([[1, "2 Sekunden"], [45, "45 Sekunden"], [89, "89 Sekunden"], [90, "2 Minuten"], [889, "15 Minuten"]])("a pause of %i seconds is told as %s", async (retryAfter, told) => {
  server([429, { error: "throttled", retryAfter }]);
  const said = await signIn.confirm("falsch");
  expect(said.ok ? "" : signInErrorText(REFUSED, said)).toBe(`Zu viele Versuche. In ${told} geht es weiter.`);
});

test.each([[3539, "59 Minuten"], [5, "5 Sekunden"]])("too many tries with an invitation tell a pause of %i seconds as %s", async (retryAfter, told) => {
  server([429, { error: "throttled", retryAfter }]);
  expect(await accept("code", "geheim")).toEqual({ error: `Zu viele Versuche. In ${told} geht es weiter.`, gone: false });
});

test("a used invitation is told apart from a password that does not do", async () => {
  server([422, { error: "invitation_gone" }]);
  expect(await accept("code", "geheim")).toMatchObject({ gone: true });
  server([422, { error: "password_taken" }]);
  expect(await accept("code", "geheim")).toMatchObject({ gone: false });
});

test("an invitation opens the app", async () => {
  server([200, { short: true }], [200, answer()]);
  expect(await accept("code", "geheim")).toEqual({ ok: true, short: true });
  expect(asked).toEqual(["POST /api/invitation", "GET /api/state?since=0"]);
});

test("a wrong password leaves the page as it is", async () => {
  server([401, { error: "wrongPassword" }]);
  expect(await signIn.confirm("falsch")).toMatchObject({ ok: false, error: "wrongPassword" });
  expect(state.stage).toBe("ready");
});

test("a server that cannot open its data asks for the password", async () => {
  server([423, { error: "start_locked" }]);
  await sync();
  expect(state.stage).toBe("moved");
});

test("opening a moved server waits until the app answers", async () => {
  set({ stage: "moved" });
  server([200, {}], [423, { error: "start_locked" }], [502, {}], [401, { error: "signed_out" }], [401, { error: "signed_out" }]);
  const opened = unlock("geheim");
  await vi.advanceTimersByTimeAsync(5000);
  expect(await opened).toEqual({ ok: true });
  expect(asked).toEqual(["POST /api/start-secret", ...Array(4).fill("GET /api/state?since=0")]);
  expect(state.stage).toBe("locked");
});

test("a moved server says what was wrong with the password", async () => {
  set({ stage: "moved" });
  server([403, { error: "start_secret" }]);
  expect(await unlock("falsch")).toEqual({ error: "Das ist weder das Passwort noch einer der Wiederherstellungscodes." });
  expect(asked).toEqual(["POST /api/start-secret"]);
});

const again = (askPassword: boolean): Said => [403, { error: "signInAgain", askPassword }];
const share = () => confirmed(() => ask<{ result: string }>("POST", "do", { command: { do: "inviteAgain" } }));
/** Opens the question the way a page does that shows it. */
async function asking() {
  const stop = question.reauth.subscribe(() => {});
  const shared = share();
  await vi.waitFor(() => expect(question.reauth.state().asking).toBe(true));
  return { shared, stop };
}

test("a change that an old sign-in may not make waits for the password and goes out again", async () => {
  server(again(true), [200, { fresh: false }], [200, {}], [200, { fresh: true }], [200, { result: "code" }]);
  const { shared, stop } = await asking();
  question.reauth.set("geheim");
  await question.reauth.submit();
  expect(await shared).toEqual({ result: "code" });
  expect(asked).toEqual(["POST /api/do", "GET /api/signin/v1/me", "POST /api/signin/v1/me/confirm", "GET /api/signin/v1/me", "POST /api/do"]);
  stop();
});

test("somebody with a second factor gives a code beside the password", async () => {
  server(again(true), [200, { fresh: false, twoFactor: true }], [401, { error: "wrongCode" }], [200, {}], [200, { fresh: true }], [200, { result: "code" }]);
  const { shared, stop } = await asking();
  expect(asksCode()).toBe(true);
  question.reauth.set("geheim");
  typeCode("000000");
  await question.reauth.submit();
  expect(question.reauth.state()).toMatchObject({ asking: true, error: "wrongCode" });
  typeCode(" 123456 ");
  await question.reauth.submit();
  expect(await shared).toEqual({ result: "code" });
  expect(sent.slice(2, 4)).toEqual([{ password: "geheim", code: "000000" }, { password: "geheim", code: "123456" }]);
  stop();
});

test("the sign-in's own question wants a code only from those who have a second factor", async () => {
  for (const askCode of [true, undefined]) {
    server([403, { error: "signInAgain", askPassword: true, askCode }], [200, {}], [200, { codes: [] }]);
    const stop = signIn.reauth.subscribe(() => {});
    const renewed = signIn.newRecoveryCodes();
    await vi.waitFor(() => expect(signIn.reauth.state().asking).toBe(true));
    expect(asksCode()).toBe(!!askCode);
    signIn.reauth.set("geheim");
    if (askCode) typeCode("123456");
    await signIn.reauth.submit();
    expect(await renewed).toMatchObject({ ok: true });
    expect(sent[1]).toEqual(askCode ? { password: "geheim", code: "123456" } : { password: "geheim" });
    stop();
  }
});

test("nothing is sent again once the question is closed", async () => {
  server(again(true), [200, { fresh: false }]);
  const { shared, stop } = await asking();
  question.reauth.cancel();
  expect(await shared).toBeUndefined();
  expect(asked).toHaveLength(2);
  stop();
});

test("where the password is not asked for, the way to a fresh sign-in is told", async () => {
  server(again(false));
  const code = await share().then(() => "", (e) => e.code);
  expect(sentence(code)).toMatch(/Melde dich ab und wieder an/);
  expect(asked).toHaveLength(1);
});

test("a server that fails behind the question is told", async () => {
  server(again(true), [502, {}]);
  await expect(share()).rejects.toMatchObject({ code: "internal" });
});

test.each(["password_missing", "password_too_long"])("an invitation refused with %s says why", (code) => {
  expect(sentence(code)).toMatch(/Passwort/);
});

const change = (current?: string) => ownSignIn.setPassword({ current, next: "ganz neue Worte" });
const sealed = (codes: number): Said => [200, { sealed: true, readable: false, codes }];

test.each([[3, true], [0, false]])("a new password of the owner is followed by the offer of new codes, with %i left", async (codes, had) => {
  server([200, answer()]);
  await sync();
  server([200, {}], sealed(codes));
  expect(await change("geheim")).toMatchObject({ ok: true });
  await vi.waitFor(() => expect(state.sheet).toEqual({ kind: "codes", had, renewable: true }));
  expect(asked).toEqual(["PUT /api/signin/v1/me/password", "GET /api/encryption"]);
});

test.each([
  ["of somebody else", { person: { id: "2", name: "Mara", owner: false } }, "geheim", [200, {}]],
  ["that is the first one", {}, undefined, [200, {}]],
  ["that was refused", {}, "falsch", [401, { error: "wrongPassword" }]],
] as [string, object, string | undefined, Said][])("a password %s brings no offer of codes", async (_, who, current, said) => {
  server([200, answer(who)]);
  await sync();
  server(said, sealed(3));
  await change(current);
  await vi.advanceTimersByTimeAsync(0);
  expect(asked).toEqual(["PUT /api/signin/v1/me/password"]);
  expect(state.sheet).toBeNull();
});

/** The owner with a new password, whose key took over at this time. */
async function changedPassword() {
  server([200, answer()]);
  await sync();
  server([200, {}], sealed(3));
  await change("geheim");
  await vi.waitFor(() => expect(state.sheet).not.toBeNull());
}
const key = (renewed: string | null): Said => [200, { sealed: true, readable: false, codes: 0, renewed }];

test.each([["2026-12-24T10:00:00Z", true, { kind: "codes", had: false, renewed: true }], [null, false, null]])("a new key is waited for, and one from %s counts as done: %s", async (renewed, done, sheet) => {
  await changedPassword();
  server(key(null), [200, {}], [503, { error: "renewing" }], [502, {}], [503, { error: "renewing" }], [200, answer()], key(renewed));
  const renewal = renewKey();
  await vi.waitFor(() => expect(state.stage).toBe("renewing"));
  expect(state.sheet).toBeNull();
  await vi.advanceTimersByTimeAsync(5000);
  expect(await renewal).toBe(done);
  expect(state.sheet).toEqual(sheet);
  expect(asked.slice(0, 3)).toEqual(["GET /api/encryption", "POST /api/encryption/renew", "GET /api/state?since=1"]);
  expect(sent[1]).toEqual({ password: "ganz neue Worte", old: "geheim" });
});

test("a new key that was refused leaves the window open", async () => {
  await changedPassword();
  server(key(null), [422, { error: "disk_full" }]);
  await expect(renewKey()).rejects.toMatchObject({ code: "disk_full" });
  expect(state).toMatchObject({ stage: "ready", sheet: { kind: "codes" } });
});

test("no new key is asked for once the passwords are forgotten", async () => {
  await changedPassword();
  forgetPasswords();
  server(key(null));
  expect(await renewKey()).toBeUndefined();
  expect(asked).toEqual(["GET /api/encryption"]);
});

test("a server that gets a new key is waited for on every device", async () => {
  server([503, { error: "renewing" }]);
  await sync();
  expect(state.stage).toBe("renewing");
});

test.each([[200, { sealed: false, readable: true, codes: 0 }], [502, {}]] as Said[])("no codes are offered where the key takes none or cannot be read (%i)", async (...said) => {
  server(said);
  await offerCodes();
  expect(state.sheet).toBeNull();
});
