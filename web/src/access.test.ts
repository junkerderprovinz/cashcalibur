import { afterEach, beforeEach, expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const { keyCodes, signIn, unlock } = await import("./access.ts");
const { set, state, sync } = await import("./state.ts");

type Said = [status: number, body: object];
let asked: string[];
/** Lets the server say one thing after the other, the last one for good. */
function server(...said: Said[]) {
  asked = [];
  vi.stubGlobal("fetch", async (url: string, init: RequestInit = {}) => {
    asked.push(`${init.method ?? "GET"} ${url}`);
    const [status, body] = said.length > 1 ? said.shift()! : said[0];
    return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
  });
}
beforeEach(() => { vi.useFakeTimers(); set({ stage: "ready" }); });
afterEach(() => vi.useRealTimers());

test("a session that was ended elsewhere leads to the sign-in", async () => {
  server([401, { error: "signInFirst" }]);
  await signIn.me();
  expect(state.stage).toBe("locked");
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
  server([200, {}], [423, { error: "start_locked" }], [502, {}], [401, { error: "signed_out" }]);
  const opened = unlock("geheim");
  await vi.advanceTimersByTimeAsync(5000);
  expect(await opened).toEqual({ ok: true });
  expect(asked).toEqual(["POST /api/start-secret", ...Array(3).fill("GET /api/state?since=0")]);
  expect(state.stage).toBe("locked");
});

test("a moved server says what was wrong with the password", async () => {
  set({ stage: "moved" });
  server([403, { error: "start_secret" }]);
  expect(await unlock("falsch")).toEqual({ error: "Das ist weder das Passwort noch einer der Wiederherstellungscodes." });
  expect(asked).toEqual(["POST /api/start-secret"]);
});

test("new codes for the encryption ask for the password when the sign-in is old", async () => {
  server([403, { error: "signInAgain", askPassword: true }], [200, {}], [200, { codes: ["A-B"] }]);
  const stop = keyCodes.reauth.subscribe(() => {});
  const made = keyCodes.newRecoveryCodes();
  await vi.waitFor(() => expect(keyCodes.reauth.state().asking).toBe(true));
  keyCodes.reauth.set("geheim");
  await keyCodes.reauth.submit();
  expect(await made).toEqual({ ok: true, value: { codes: ["A-B"] } });
  expect(asked).toEqual(["POST /api/encryption/codes", "POST /api/signin/v1/me/confirm", "POST /api/encryption/codes"]);
  stop();
});
