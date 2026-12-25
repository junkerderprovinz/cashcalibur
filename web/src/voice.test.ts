import { beforeAll, beforeEach, expect, test, vi } from "vitest";

/** A browser that listens the way the test wants it to. */
let ear: { onresult: (e: object) => void; onerror: (e: { error: string }) => void; onend: () => void };
class Recognition {
  constructor() { ear = this as unknown as typeof ear; }
  start() {}
  abort() {}
}
vi.mock("./glyph.tsx", () => ({ Glyph: () => null }));
vi.stubGlobal("window", { SpeechRecognition: Recognition, setTimeout, document: { addEventListener() {} } });
vi.stubGlobal("localStorage", { getItem: () => null });
let state: typeof import("./state.ts");
let useVoice: typeof import("./voice.tsx").useVoice;
beforeAll(async () => { [state, { useVoice }] = await Promise.all([import("./state.ts"), import("./voice.tsx")]); });
beforeEach(() => state.set({ toast: null }));

const end = (error?: string) => {
  const done = vi.fn();
  useVoice(done).start();
  if (error) ear.onerror({ error });
  ear.onend();
  expect(done).not.toHaveBeenCalled();
  return state.state.toast;
};
test("a dictation that fails says why", () => {
  expect(end("network")).toBe("Die Spracherkennung deines Browsers antwortet gerade nicht.");
  expect(end("audio-capture")).toBe("Ich finde kein Mikrofon.");
  expect(end("not-allowed")).toBe("Der Browser darf das Mikrofon nicht benutzen.");
  expect(end("no-speech")).toBe("Ich habe nichts gehört.");
  expect(end()).toBe("Ich habe nichts gehört.");
});
test("a dictation that was broken off says nothing", () => {
  expect(end("aborted")).toBeNull();
});
test("what was understood before the trouble still counts", () => {
  const done = vi.fn();
  useVoice(done).start();
  ear.onresult({ results: [[{ transcript: "5 Euro beim Bäcker" }]] });
  ear.onerror({ error: "network" });
  ear.onend();
  expect(done).toHaveBeenCalledWith("5 Euro beim Bäcker");
  expect(state.state.toast).toBeNull();
});
