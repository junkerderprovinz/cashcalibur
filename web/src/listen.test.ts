import { afterEach, expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
vi.stubGlobal("document", { hidden: false, addEventListener: () => {}, removeEventListener: () => {} });
const fetched = vi.fn(async () => new Response("{}", { status: 503 }));
vi.stubGlobal("fetch", fetched);

class Source {
  static CLOSED = 2;
  static all: Source[] = [];
  readyState = 0;
  onerror?: () => void;
  constructor() { Source.all.push(this); }
  close() { this.readyState = Source.CLOSED; }
  refuse() { this.close(); this.onerror?.(); }
}
vi.stubGlobal("EventSource", Source);
vi.useFakeTimers();
const { listen, set, state } = await import("./state.ts");

afterEach(() => { Source.all = []; fetched.mockClear(); });

test("listens again after a proxy has refused it", async () => {
  const stop = listen();
  Source.all[0].refuse();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(Source.all).toHaveLength(2);
  expect(fetched).toHaveBeenCalled();
  stop();
});

test("leaves a break to the browser, which connects again by itself", async () => {
  const stop = listen();
  Source.all[0].onerror?.();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(Source.all).toHaveLength(1);
  stop();
});

test("leads to the sign-in at once when the news end with the session", async () => {
  set({ stage: "ready" });
  fetched.mockImplementation(async () => Response.json({ error: "signed_out" }, { status: 401 }));
  const stop = listen();
  Source.all[0].onerror?.();
  await vi.advanceTimersByTimeAsync(500);
  expect(state.stage).toBe("locked");
  stop();
  const before = fetched.mock.calls.length;
  await vi.advanceTimersByTimeAsync(60_000);
  expect([Source.all.length, fetched.mock.calls.length]).toEqual([1, before]);
});

test("stays silent once nobody listens", async () => {
  const stop = listen();
  Source.all[0].refuse();
  stop();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(Source.all).toHaveLength(1);
});
