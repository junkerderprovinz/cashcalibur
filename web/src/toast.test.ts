import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { answer, booking, shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
const { forget, state, sync } = await import("./state.ts");
const { holdToast, linger, say, sayDone, takeBack, tell } = await import("./store.ts");

const asked: unknown[] = [];
/** Answers every command with this, and the state with one booking. */
function server(reply: object, status = 200) {
  vi.stubGlobal("fetch", async (_: string, init?: RequestInit) => {
    if (!init?.body) return Response.json(answer({ bookings: [booking("1", "Kiosk")] }));
    asked.push(JSON.parse(init.body as string).command);
    return Response.json(reply, { status });
  });
}
const done = (undo?: string) => ({ result: null, undo, state: answer({ full: false }) });
beforeEach(async () => {
  vi.useFakeTimers();
  asked.length = 0;
  server(done("mark"));
  await sync();
});
afterEach(() => { vi.useRealTimers(); forget(); });

test("a change is taken back with the button beside the word on it", async () => {
  await tell({ do: "deleteBooking", id: "1" });
  sayDone("Kiosk ist gelöscht.");
  expect([state.toast, state.undo]).toEqual(["Kiosk ist gelöscht.", "mark"]);
  server(done());
  await takeBack();
  expect(asked).toEqual([{ do: "deleteBooking", id: "1" }, { do: "undo", id: "mark" }]);
  expect([state.toast, state.undo]).toEqual(["Alles ist wieder wie vorher.", null]);
});

test("the button only belongs to the change it was offered for", async () => {
  await tell({ do: "deleteBooking", id: "1" });
  sayDone("Kiosk ist gelöscht.");
  say("Gespeichert.");
  expect(state.undo).toBeNull();
  server(done());
  await tell({ do: "prefs", patch: {} });
  sayDone("Das bleibt so.");
  expect(state.undo).toBeNull();
  await takeBack();
  expect(asked).toHaveLength(2);
});

test("a word with a button stays longer, and as long as somebody is on it", async () => {
  await tell({ do: "deleteBooking", id: "1" });
  say("Gespeichert.");
  vi.advanceTimersByTime(4000);
  expect(state.toast).toBeNull();
  await tell({ do: "deleteBooking", id: "1" });
  sayDone("Kiosk ist gelöscht.");
  vi.advanceTimersByTime(19_000);
  holdToast();
  vi.advanceTimersByTime(60_000);
  expect(state.undo).toBe("mark");
  linger();
  vi.advanceTimersByTime(20_000);
  expect([state.toast, state.undo]).toEqual([null, null]);
});

test("what cannot be taken back any more says so", async () => {
  await tell({ do: "deleteBooking", id: "1" });
  sayDone("Kiosk ist gelöscht.");
  server({ error: "undo_changed" }, 422);
  await takeBack();
  expect([state.toast, state.undo]).toEqual(["Daran hat sich inzwischen etwas geändert, deshalb lasse ich alles, wie es ist.", null]);
});

test("a word from the sign-in card has no button, though the card says how good the news is", () => {
  const notify: (message: string, severity: string) => void = say;
  notify("Das Passwort ist gespeichert.", "success");
  expect([state.toast, state.undo]).toEqual(["Das Passwort ist gespeichert.", null]);
});
