import { createRoot, createSignal } from "solid-js";
import { expect, test } from "vitest";
import { usePane } from "./pane.ts";

const pane = (ids: string[]) => createRoot(() => {
  const [list, setList] = createSignal(ids.map((id) => ({ id })));
  const { current, pick } = usePane(list);
  return { shown: () => current()?.id, pick, now: (ids: string[]) => setList(ids.map((id) => ({ id }))) };
});

test("the pane shows the first of the list until something is picked", () => {
  const p = pane(["a", "b"]);
  expect(p.shown()).toBe("a");
  p.pick("b");
  expect(p.shown()).toBe("b");
});

test("a new first one does not push out what the pane shows", () => {
  const p = pane(["a", "b"]);
  p.now(["new", "a", "b"]);
  expect(p.shown()).toBe("a");
});

test("the pane goes on to the first one when what it shows is gone, and stays there", () => {
  const p = pane(["a", "b"]);
  p.pick("b");
  p.now(["a"]);
  expect(p.shown()).toBe("a");
  p.now(["new", "a"]);
  expect(p.shown()).toBe("a");
  p.now([]);
  expect(p.shown()).toBeUndefined();
});
