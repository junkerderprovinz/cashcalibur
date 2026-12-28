import { afterEach, expect, test, vi } from "vitest";

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} });
const page = { hidden: false, turned: () => {}, addEventListener: (_: string, turned: () => void) => { page.turned = turned; }, removeEventListener: () => {} };
vi.stubGlobal("document", page);
/** Sends the page to the back or brings it to the front. */
const turn = (hidden: boolean) => { page.hidden = hidden; page.turned(); };
const fetched = vi.fn(async (_: string) => new Response("{}", { status: 503 }));
vi.stubGlobal("fetch", fetched);

class Source {
  static CLOSED = 2;
  static all: Source[] = [];
  readyState = 0;
  onopen?: () => void;
  onerror?: () => void;
  onmessage?: (e: { data: string }) => void;
  constructor() { Source.all.push(this); }
  close() { this.readyState = Source.CLOSED; }
  refuse() { this.close(); this.onerror?.(); }
}
vi.stubGlobal("EventSource", Source);
vi.useFakeTimers();
const { forget, listen, set, state, sync } = await import("./state.ts");
const { answer } = await import("./fake-state.ts");

afterEach(() => { Source.all = []; page.hidden = false; forget(); fetched.mockReset().mockImplementation(async () => new Response("{}", { status: 503 })); });

test("listens again after a proxy has refused it", async () => {
  const stop = listen(() => {}, () => {});
  Source.all[0].refuse();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(Source.all).toHaveLength(2);
  expect(fetched).toHaveBeenCalled();
  stop();
});

test("leaves a break to the browser, which connects again by itself", async () => {
  const stop = listen(() => {}, () => {});
  Source.all[0].onerror?.();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(Source.all).toHaveLength(1);
  stop();
});

test("tells when the news are back after a break", () => {
  const back = vi.fn();
  const stop = listen(() => {}, back);
  Source.all[0].onopen!();
  expect(back).not.toHaveBeenCalled();
  Source.all[0].onerror!();
  Source.all[0].onopen!();
  Source.all[0].onopen!();
  expect(back).toHaveBeenCalledTimes(1);
  stop();
});

test("leads to the sign-in at once when the news end with the session", async () => {
  set({ stage: "ready" });
  fetched.mockImplementation(async () => Response.json({ error: "signed_out" }, { status: 401 }));
  const stop = listen(() => {}, () => {});
  Source.all[0].onerror?.();
  await vi.advanceTimersByTimeAsync(500);
  expect(state.stage).toBe("locked");
  stop();
  const before = fetched.mock.calls.length;
  await vi.advanceTimersByTimeAsync(60_000);
  expect([Source.all.length, fetched.mock.calls.length]).toEqual([1, before]);
});

test("stays silent once nobody listens", async () => {
  const stop = listen(() => {}, () => {});
  Source.all[0].refuse();
  stop();
  await vi.advanceTimersByTimeAsync(10_000);
  expect(Source.all).toHaveLength(1);
});

/** Holds every answer of the server back until the test hands it over. */
function held() {
  const waiting: ((r: Response) => void)[] = [];
  fetched.mockImplementation(() => new Promise<Response>((go) => { waiting.push(go); }));
  return async (rev: number, more = {}) => { waiting.shift()!(Response.json(answer({ rev, ...more }))); await vi.advanceTimersByTimeAsync(0); };
}
const asked = () => fetched.mock.calls.map(([url]) => String(url));

test("a change told of while a request is under way is fetched after it", async () => {
  const give = held();
  const stop = listen(() => {}, () => {});
  void sync();
  Source.all[0].onmessage!({ data: "34" });
  Source.all[0].onmessage!({ data: "35" });
  await give(34);
  expect(asked()).toEqual(["/api/state?since=0", "/api/state?since=34"]);
  await give(35);
  expect([state.rev, fetched.mock.calls.length]).toEqual([35, 2]);
  stop();
});

test("missed changes are asked for once more and not over and over", async () => {
  const give = held();
  const stop = listen(() => {}, () => {});
  void sync();
  Source.all[0].onmessage!({ data: "0" });
  await give(34);
  await give(34);
  expect(fetched).toHaveBeenCalledTimes(2);
  stop();
});

test("a page in the back lets go of its connection and takes it up in front", async () => {
  const stop = listen(() => {}, () => {});
  turn(true);
  await vi.advanceTimersByTimeAsync(5000);
  expect(Source.all[0].readyState).toBe(0);
  await vi.advanceTimersByTimeAsync(60_000);
  expect([Source.all.length, Source.all[0].readyState]).toEqual([1, Source.CLOSED]);
  turn(false);
  expect(Source.all).toHaveLength(2);
  expect(fetched).toHaveBeenCalledTimes(1);
  stop();
});

test("a short look elsewhere keeps the connection", async () => {
  const stop = listen(() => {}, () => {});
  turn(true);
  await vi.advanceTimersByTimeAsync(3000);
  turn(false);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(Source.all).toHaveLength(1);
  stop();
});

test("coming back to a server that is gone is told once", async () => {
  const unheard = vi.fn();
  const stop = listen(unheard, () => {});
  Source.all[0].onerror?.();
  await vi.advanceTimersByTimeAsync(60_000);
  expect(unheard).not.toHaveBeenCalled();
  turn(true);
  turn(false);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(unheard).toHaveBeenCalledTimes(1);
  fetched.mockImplementation(async () => Response.json(answer({ rev: 1 })));
  turn(true);
  turn(false);
  await vi.advanceTimersByTimeAsync(60_000);
  expect(unheard).toHaveBeenCalledTimes(1);
  stop();
});

test("asks for the new day after midnight, and again while the server still has the old one", async () => {
  vi.setSystemTime("2026-12-24T23:50");
  let today = "2026-12-24";
  fetched.mockImplementation(async () => Response.json(answer({ rev: 1, today })));
  await sync();
  fetched.mockClear();
  const stop = listen(() => {}, () => {});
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
