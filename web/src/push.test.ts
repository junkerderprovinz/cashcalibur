import { afterEach, expect, test, vi } from "vitest";
import { shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
const { keepHearing, tellLanguage, wasTapped } = await import("./push.ts");

const key = (...bytes: number[]) => btoa(String.fromCharCode(...bytes));
let done: string[];
/** A browser that already receives messages with this key. */
function browser(known?: number[]) {
  done = [];
  vi.stubGlobal("Notification", { permission: "granted" });
  vi.stubGlobal("window", { Notification });
  const old = known && { options: { applicationServerKey: new Uint8Array(known).buffer }, unsubscribe: async () => { done.push("unsubscribe"); } };
  const pushManager = { getSubscription: async () => old ?? null, subscribe: async () => { done.push("subscribe"); return { toJSON: () => ({}) }; } };
  vi.stubGlobal("navigator", { serviceWorker: { ready: Promise.resolve({ pushManager }) } });
  vi.stubGlobal("fetch", async (url: string, init: RequestInit) => { done.push(`${init.method} ${url}`); return Response.json({ key: key(1, 2) }); });
}
afterEach(() => vi.unstubAllGlobals());

test.each([
  ["another server", [9, 9], ["GET /api/push", "unsubscribe", "subscribe", "PUT /api/push"]],
  ["this server", [1, 2], ["GET /api/push", "subscribe", "PUT /api/push"]],
  ["none", undefined, ["GET /api/push", "subscribe", "PUT /api/push"]],
])("a browser that knows the key of %s signs up", async (_, known, steps) => {
  browser(known);
  keepHearing();
  await vi.waitFor(() => expect(done).toEqual(steps));
});

test("a review opens by itself once for each message that was tapped", async () => {
  const notes = new Set(["/2026-12"]);
  const caches = { open: async () => ({ delete: async (key: string) => notes.delete(key) }) };
  vi.stubGlobal("window", { caches });
  vi.stubGlobal("caches", caches);
  expect([await wasTapped("2026-11"), await wasTapped("2026-12"), await wasTapped("2026-12")]).toEqual([false, true, false]);
});

test("a browser that keeps nothing for the page has had no message tapped", async () => {
  vi.stubGlobal("window", {});
  expect(await wasTapped("2026-12")).toBe(false);
});

test("the service worker learns the language of the page", async () => {
  const kept = new Map<string, Response>();
  const caches = { open: async (name: string) => ({ put: async (key: string, value: Response) => { kept.set(name + key, value); } }) };
  vi.stubGlobal("window", { caches });
  vi.stubGlobal("caches", caches);
  await tellLanguage();
  expect(await kept.get("language/")!.json()).toMatchObject({ language: "de" });
});
