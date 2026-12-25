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
const { listen, set, state, sync } = await import("./state.ts");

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

const reply = (today: string) => ({
  rev: 1, full: false, gone: [], today, currency: "EUR", person: { name: "", owner: true }, bookings: [], prefs: {}, ki: {}, accounts: [], banks: [], categories: [], contracts: [],
  candidates: [], rules: [], goals: [], loans: [], projects: [], positions: [], coins: {}, upcoming: [], worth: [], partner: null, locked: false,
});

test("asks for the new day after midnight, and again while the server still has the old one", async () => {
  vi.setSystemTime("2026-12-24T23:50");
  let today = "2026-12-24";
  fetched.mockImplementation(async () => Response.json(reply(today)));
  await sync();
  fetched.mockClear();
  const stop = listen();
  await vi.advanceTimersByTimeAsync(9 * 60_000);
  expect(fetched).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(2 * 60_000);
  expect([fetched.mock.calls.length, state.today]).toEqual([1, "2026-12-24"]);
  today = "2026-12-25";
  await vi.advanceTimersByTimeAsync(20 * 60_000);
  expect([fetched.mock.calls.length, state.today]).toEqual([2, "2026-12-25"]);
  await vi.advanceTimersByTimeAsync(24 * 60 * 60_000);
  expect(fetched.mock.calls.length).toBeGreaterThan(2);
  stop();
  fetched.mockClear();
  await vi.advanceTimersByTimeAsync(48 * 60 * 60_000);
  expect(fetched).not.toHaveBeenCalled();
});
