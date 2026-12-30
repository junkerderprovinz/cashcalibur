import { afterEach, expect, test, vi } from "vitest";
import { ask, fromCents, load, reach, readReply, toCents, type Reply } from "./wire.ts";

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

test("sums become euros and go back as whole cents", () => {
  const goal = { name: "Rad", target: 120050, feeds: [{ key: "a", amount: 1999 }], account: "3" };
  expect(fromCents(goal)).toEqual({ name: "Rad", target: 1200.5, feeds: [{ key: "a", amount: 19.99 }], account: "3" });
  expect(toCents(fromCents(goal))).toEqual(goal);
  expect(toCents({ amount: 0.1 + 0.2 })).toEqual({ amount: 30 });
});

test("rates, days and pieces are left alone", () => {
  expect(fromCents({ rate: 3.5, day: 12, coins: [["BTC", 0.5]], every: 3 })).toEqual({ rate: 3.5, day: 12, coins: [["BTC", 0.5]], every: 3 });
});

test("prices of shares and coins stay as they came", () => {
  const list = { bookings: [], accounts: [], categories: [], contracts: [], candidates: [], goals: [], loans: [], projects: [], upcoming: [{ day: "2026-12-30", name: "Gehalt", amount: 294000 }], worth: [] };
  const reply = readReply({ ...list, positions: [{ price: 118.42 }], coins: { BTC: { price: 82400 } } } as unknown as Reply);
  expect(reply.positions[0].price).toBe(118.42);
  expect(reply.coins.BTC.price).toBe(82400);
  expect(reply.upcoming[0]).toMatchObject({ id: "2026-12-30 Gehalt", amount: 2940, account: "" });
});

test("a refusal that comes late, after the answer has begun, is still one", async () => {
  vi.stubGlobal("fetch", async () => new Response('   {"error":"ki_unclear"}', { headers: { "content-type": "application/json" } }));
  await expect(ask("POST", "ki/receipt")).rejects.toMatchObject({ code: "ki_unclear" });
});

test("a sum no server could store is refused here", () => {
  expect(() => toCents({ do: "addBooking", amount: 1e20 })).toThrow("amount_too_large");
  expect(toCents({ amount: -1e11 })).toEqual({ amount: -1e13 });
});

test("a page of a proxy is no answer", async () => {
  vi.stubGlobal("fetch", async () => new Response("<h1>Anmeldung</h1>", { headers: { "content-type": "text/html" } }));
  await expect(ask("GET", "state")).rejects.toMatchObject({ code: "offline" });
});

/** Keeps the ids that arrive and answers as told, the last way for good. */
function presses(...answers: (() => Response)[]) {
  const ids: (string | null)[] = [];
  vi.stubGlobal("fetch", async (_: string, init: RequestInit) => {
    ids.push(new Headers(init.headers).get("idempotency-key"));
    return (answers.length > 1 ? answers.shift()! : answers[0])();
  });
  return ids;
}
const lost = () => Response.error();
const fine = () => Response.json({});
const pay = (amount: number, since: number) => ask("POST", "do", { command: { do: "payIn", id: "1", amount } }, since);

test("the same press keeps its id until an answer came", async () => {
  const ids = presses(lost, lost, fine);
  await expect(pay(5000, 7)).rejects.toMatchObject({ code: "internal" });
  await expect(pay(5000, 8)).rejects.toMatchObject({ code: "internal" });
  await pay(5000, 8);
  await pay(5000, 9);
  expect(ids[0]).toMatch(/^[0-9a-f]{32}$/);
  expect(ids.slice(0, 3)).toEqual([ids[0], ids[0], ids[0]]);
  expect(ids[3]).not.toBe(ids[0]);
});

test("another press in between or a long time makes it a new one", async () => {
  vi.useFakeTimers();
  const ids = presses(lost);
  const go = (amount: number) => pay(amount, 7).catch(() => undefined);
  await go(5000);
  await go(100);
  await go(5000);
  await vi.advanceTimersByTimeAsync(3_600_000);
  await go(5000);
  expect(new Set(ids).size).toBe(4);
});

test("a file goes out with the revision in the address and is known again by its name", async () => {
  const seen: string[] = [];
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
    seen.push(url, new Headers(init.headers).get("idempotency-key")!);
    return new Response(null, { status: 504 });
  });
  const form = (name: string) => { const f = new FormData(); f.append("file", new File(["a"], name, { lastModified: 1 })); return f; };
  for (const [name, since] of [["a.csv", 3], ["a.csv", 4], ["b.csv", 4]] as const) await expect(ask("POST", "move-in?from=ynab", form(name), since)).rejects.toMatchObject({ code: "offline" });
  expect([seen[0], seen[2]]).toEqual(["/api/move-in?from=ynab&since=3", "/api/move-in?from=ynab&since=4"]);
  expect([seen[1] === seen[3], seen[3] === seen[5]]).toEqual([true, false]);
});

test("reading needs no id", async () => {
  const ids = presses(fine);
  await ask("GET", "state?since=1");
  expect(ids).toEqual([null]);
});

test("a file comes under the name the server gives it", async () => {
  vi.stubGlobal("fetch", async () => new Response("a;b", { headers: { "content-disposition": 'attachment; filename="cashcalibur-2026-12-22.csv"' } }));
  const { name, file } = await load("export.csv");
  expect([name, await file.text()]).toEqual(["cashcalibur-2026-12-22.csv", "a;b"]);
});

test("a file that is made first is asked for with a POST", async () => {
  const asked: unknown[] = [];
  vi.stubGlobal("fetch", async (path: string, init: RequestInit) => { asked.push([init.method, path]); return new Response(""); });
  await load("backup", "POST");
  await load("export.csv");
  expect(asked).toEqual([["POST", "/api/backup"], ["GET", "/api/export.csv"]]);
});

test("a file the server cannot make is refused and not saved", async () => {
  vi.stubGlobal("fetch", async () => Response.json({ error: "internal" }, { status: 500 }));
  await expect(load("backup")).rejects.toMatchObject({ code: "internal" });
  vi.stubGlobal("fetch", async () => new Response("<h1>Anmeldung</h1>", { headers: { "content-type": "text/html" } }));
  await expect(load("backup")).rejects.toMatchObject({ code: "offline" });
  vi.stubGlobal("fetch", async () => new Response(new ReadableStream({ start: (c) => c.error(new Error("cut off")) })));
  await expect(load("backup")).rejects.toMatchObject({ code: "offline" });
});

test("every request names the chosen language", async () => {
  const asked: (string | null)[] = [];
  vi.stubGlobal("fetch", async (_: string, init: RequestInit) => { asked.push(new Headers(init.headers).get("accept-language")); return Response.json({}); });
  await ask("GET", "state");
  await ask("POST", "do", { command: {} });
  await load("export.csv");
  await reach("/api/signin/v1/me");
  expect(asked).toEqual(["de", "de", "de", "de"]);
});
