import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { byPassword, cover, mayPass, signedIn } from "./curtain.ts";

/** As much of an element as the curtain asks for. */
class Box extends EventTarget {
  children: Box[] = [];
  scrollTop = 0;
  scrollLeft = 0;
  parent?: Box;
  append(...boxes: Box[]) { for (const box of boxes) { box.remove(); box.parent = this; this.children.push(box); } }
  remove() { if (this.parent) this.parent.children = this.parent.children.filter((c) => c !== this); this.parent = undefined; }
  querySelectorAll() { return this.children; }
  scrollTo({ top, left }: { top: number; left: number }) { this.scrollTop = top; this.scrollLeft = left; }
  focus() { page.activeElement = this; }
}
const page = { body: new Box(), activeElement: null as Box | null, createElement: () => new Box() };
let added = () => {};
const front = new Box();
const draw = (body: HTMLElement) => { (body as unknown as Box).append(front); return () => front.remove(); };
beforeEach(() => {
  page.body = new Box();
  vi.stubGlobal("document", page);
  vi.stubGlobal("MutationObserver", class { constructor(run: () => void) { added = run; } observe() {} disconnect() {} });
});
afterEach(() => vi.unstubAllGlobals());

test("the app is out of the page behind the curtain and comes back as it was left", () => {
  const app = page.body;
  const list = new Box();
  app.append(list);
  list.scrollTop = 700;
  list.focus();
  const lift = cover(draw);
  expect(page.body).not.toBe(app);
  expect(page.body.children).toEqual([front]);
  list.scrollTop = 0;
  page.activeElement = null;
  lift();
  expect(page.body).toBe(app);
  expect(app.children).toEqual([list]);
  expect(list.scrollTop).toBe(700);
  expect(page.activeElement).toBe(list);
});

test("what the app adds to the page meanwhile waits with it", () => {
  const app = page.body;
  cover(draw);
  const choices = new Box();
  page.body.append(choices);
  added();
  expect(page.body.children).toEqual([front]);
  expect(app.children).toEqual([choices]);
});

test("the app hears no key that is pressed at the curtain", () => {
  cover(draw);
  const key = new Event("keydown", { bubbles: true });
  const stop = vi.spyOn(key, "stopPropagation");
  page.body.dispatchEvent(key);
  expect(stop).toHaveBeenCalled();
});

test("the way by password opens the curtain once, and only after somebody has signed in", () => {
  signedIn();
  expect(mayPass()).toBe(false);
  byPassword();
  expect(mayPass()).toBe(false);
  signedIn();
  expect([mayPass(), mayPass()]).toEqual([true, false]);
  signedIn();
  expect(mayPass()).toBe(false);
});
