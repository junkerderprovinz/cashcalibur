import { expect, test } from "vitest";
import { byPassword, holdOpen, mayPass, signedIn } from "./curtain.ts";

class Dialog extends EventTarget {
  open = false;
  setAttribute() {}
  showModal() { this.open = true; }
  close() { this.open = false; this.dispatchEvent(new Event("close")); }
}

test("only the app closes a dialog that is held open", () => {
  const box = new Dialog();
  const letGo = holdOpen(box as unknown as HTMLDialogElement);
  expect(box.dispatchEvent(new Event("cancel", { cancelable: true }))).toBe(false);
  box.close();
  expect(box.open).toBe(true);
  letGo();
  expect(box.open).toBe(false);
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
