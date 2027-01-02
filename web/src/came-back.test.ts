import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import type { Account, Bank, Person } from "./data.ts";
import { shelf } from "./fake-state.ts";
import { Refused } from "./wire.ts";

const { shared, server } = vi.hoisted(() => ({
  shared: { stage: "ready", consent: "Hafenbank" as string | undefined, person: { id: "1" }, today: "2026-12-24", bookings: [], positions: [], accounts: [] as Account[], banks: [] as Bank[], people: [] as Person[] },
  server: { ask: vi.fn(), sync: vi.fn(async () => {}) },
}));
vi.mock("./state.ts", () => ({ state: shared, sync: server.sync }));
vi.mock("./wire.ts", async (real) => ({ ...(await real<object>()), ask: server.ask }));
const replaceState = vi.fn();
vi.stubGlobal("history", { replaceState });

const close = vi.fn();
vi.stubGlobal("close", close);
/** The pages of one test, which would otherwise hear what the next test says. */
const lines: BroadcastChannel[] = [];
vi.stubGlobal("BroadcastChannel", class extends BroadcastChannel {
  constructor(name: string) { super(name); lines.push(this); }
});

/** The page as it opens under this address. */
async function at(search: string) {
  vi.stubGlobal("location", { search, pathname: "/", hash: "" });
  vi.resetModules();
  return import("./came-back.ts");
}
/** The page after a bank has been confirmed on it, with the newest account from before. */
async function after(bank: string, known: string | null) {
  const page = await at("?arrived=123456");
  server.ask.mockResolvedValueOnce({ bank, known });
  await page.confirmBank("123456");
  return page;
}
vi.stubGlobal("localStorage", shelf());
// The first load can take longer than a test may.
await at("");

const account = (id: string, name: string, bank: string | null): Account => ({ id, holder: "1", name, bank, connected: !!bank, balance: 0, kind: "giro" });
beforeEach(() => {
  lines.splice(0).forEach((l) => l.close());
  vi.stubGlobal("localStorage", shelf());
  vi.clearAllMocks();
  Object.assign(shared, { stage: "ready", consent: "Hafenbank" });
  shared.accounts = [account("1", "Haushalt", null), account("2", "Giro", "Nordbank"), account("3", "Giro", "Hafenbank")];
  shared.banks = ["Nordbank", "Hafenbank"].map((name) => ({ name, via: "enable", until: null, synced: null, trouble: null }));
});

test("a bank that was just allowed is asked about with what it has brought", async () => {
  const { allowed, landed } = await after("Hafenbank", "2");
  expect([allowed(), landed()]).toEqual(["Hafenbank", { bank: "Hafenbank", known: 2 }]);
});
test("a bank whose accounts are still on their way is asked about too", async () => {
  shared.accounts = shared.accounts.slice(0, 2);
  expect((await after("Hafenbank", "2")).landed()).toEqual({ bank: "Hafenbank", known: 2 });
});
test("a bank that has brought nothing new leaves no question", async () => {
  const { allowed, landed } = await after("Hafenbank", null);
  expect([allowed(), landed()]).toEqual(["Hafenbank", undefined]);
});
test("an address alone allows no bank", async () => {
  const { allowed, landed, arrival } = await at("?bank=Hafenbank&known=2&arrived=12");
  expect([allowed(), landed(), arrival()]).toEqual([undefined, undefined, undefined]);
});

test("whoever started is asked in the browser that came back", async () => {
  const page = await at("?arrived=123456");
  expect([page.arrival(), page.code()]).toEqual(["confirm", "123456"]);
  expect(replaceState).not.toHaveBeenCalled();
  server.ask.mockResolvedValueOnce({ bank: "Hafenbank", known: null });
  expect(await page.confirmBank("123456")).toBeUndefined();
  expect(server.ask).toHaveBeenCalledWith("POST", "enable/confirm", { code: "123456" });
  expect([page.arrival(), page.code(), replaceState.mock.calls.length]).toEqual([undefined, null, 1]);
});
test("a browser in which nobody is signed in shows the code", async () => {
  Object.assign(shared, { stage: "locked", consent: undefined });
  expect((await at("?arrived=123456")).arrival()).toBe("show");
});
test("whoever did not start it sees no code", async () => {
  shared.consent = undefined;
  expect((await at("?arrived=123456")).arrival()).toBe("nothing");
});
test("only the device that went to the bank asks for the code", async () => {
  const page = await at("");
  expect(page.arrival()).toBeUndefined();
  page.leaving();
  expect(page.arrival()).toBe("enter");
  expect((await at("")).arrival()).toBe("enter");
  shared.consent = undefined;
  expect((await at("")).arrival()).toBeUndefined();
});
test("a wrong code can be typed again", async () => {
  const page = await at("");
  page.leaving();
  server.ask.mockRejectedValueOnce(new Refused("confirmation_wrong"));
  expect(await page.confirmBank("000000")).toBe("confirmation_wrong");
  expect(page.arrival()).toBe("enter");
});
test("a consent that has run out ends with the reason", async () => {
  const page = await at("?arrived=123456");
  server.ask.mockRejectedValueOnce(new Refused("authorization_failed"));
  expect(await page.confirmBank("123456")).toBeUndefined();
  expect([page.arrival(), page.cameBack().trouble]).toEqual([undefined, "authorization_failed"]);
});

/** A page whose bank is open in a window of its own. */
async function withWindow() {
  const page = await at("");
  page.leaving(true);
  onTestFinished(page.drop);
  return page;
}
test("the bank's window hands over to the page that opened it and closes", async () => {
  const page = await withWindow();
  server.ask.mockResolvedValueOnce({ bank: "Hafenbank", known: "2" });
  const back = await at("?arrived=654321");
  await vi.waitFor(() => expect(page.allowed()).toBe("Hafenbank"));
  expect(server.ask.mock.calls).toEqual([["POST", "enable/confirm", { code: "654321" }]]);
  await vi.waitFor(() => expect(close).toHaveBeenCalledOnce());
  expect([back.arrival(), page.arrival()]).toEqual(["done", undefined]);
});
test("the page asks once more where connecting by itself failed", async () => {
  const page = await withWindow();
  server.ask.mockRejectedValueOnce(new Refused("offline"));
  await at("?arrived=123456");
  await vi.waitFor(() => expect(server.ask).toHaveBeenCalled());
  await vi.waitFor(() => expect([page.arrival(), page.code()]).toEqual(["confirm", "123456"]));
});
test("the page that opened the window hears why the bank said no", async () => {
  const page = await withWindow();
  const back = await at("?trouble=authorization_declined");
  await vi.waitFor(() => expect(page.cameBack().trouble).toBe("authorization_declined"));
  await vi.waitFor(() => expect(back.arrival()).toBe("done"));
  expect([page.arrival(), page.apart()]).toEqual([undefined, false]);
});
test("a consent that was used elsewhere meanwhile asks nothing", async () => {
  const page = await withWindow();
  shared.consent = undefined;
  await at("?arrived=123456");
  await vi.waitFor(() => expect(page.apart()).toBe(false));
  expect([page.arrival(), server.ask.mock.calls.length]).toEqual([undefined, 0]);
});
test("a page that is locked leaves the code to the window", async () => {
  await withWindow();
  shared.stage = "locked";
  const back = await at("?arrived=123456");
  await new Promise((done) => setTimeout(done, 50));
  expect([back.arrival(), close.mock.calls.length]).toEqual(["show", 0]);
});
test("the code is asked for when the window stays silent", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => void vi.useRealTimers());
  const page = await withWindow();
  expect(page.arrival()).toBeUndefined();
  vi.advanceTimersByTime(6000);
  expect(page.arrival()).toBe("enter");
});
