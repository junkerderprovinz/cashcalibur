import { createRoot } from "solid-js";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { useAutosave } from "./autosave.ts";

beforeEach(() => { vi.useFakeTimers(); vi.stubGlobal("window", globalThis); });
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });

const field = (save: (text: string) => Promise<unknown>) => createRoot((leave) => ({ ...useAutosave(() => "alt", save), leave }));

test("typing is saved once, after a pause", async () => {
  const save = vi.fn(async () => true);
  const f = field(save);
  f.type("n");
  f.type("neu");
  expect(f.text()).toBe("neu");
  expect(save).not.toHaveBeenCalled();
  await vi.runAllTimersAsync();
  expect(save.mock.calls).toEqual([["neu"]]);
});

test("closing the window saves what is still waiting", () => {
  const save = vi.fn(async () => true);
  const f = field(save);
  f.type("neu");
  f.leave();
  expect(save).toHaveBeenCalledWith("neu");
});

test("what was typed while saving stays in the field", async () => {
  let done = (_: boolean) => {};
  const f = field(() => new Promise<boolean>((go) => { done = go; }));
  f.type("neu");
  const saving = f.flush();
  f.type("neuer");
  done(true);
  await saving;
  expect(f.text()).toBe("neuer");
});

test("what could not be saved stays in the field and goes out with the next try", async () => {
  const save = vi.fn(async (): Promise<true | undefined> => undefined);
  const f = field(save);
  f.type("Lindenweg 5");
  await vi.runAllTimersAsync();
  expect(f.text()).toBe("Lindenweg 5");
  save.mockResolvedValue(true);
  await f.flush();
  expect(save.mock.calls).toEqual([["Lindenweg 5"], ["Lindenweg 5"]]);
  expect(f.text()).toBe("alt");
});
