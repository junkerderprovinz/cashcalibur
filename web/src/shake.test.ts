import { beforeAll, expect, test, vi } from "vitest";
import { shelf } from "./fake-state.ts";

vi.stubGlobal("localStorage", shelf());
vi.stubGlobal("window", globalThis);
let shakes: typeof import("./shake.ts");
let state: typeof import("./state.ts").state;
beforeAll(async () => { [shakes, { state }] = await Promise.all([import("./shake.ts"), import("./state.ts")]); });

/** Hands the detector one reading every 20 milliseconds and counts the shakes. */
function count(readings: [x: number, y: number, z: number][], heard = shakes.shakeOf()) {
  return readings.filter(([x, y, z], i) => heard({ x, y, z }, 10_000 + i * 20)).length;
}
/** To and fro `times` times, each way for 100 milliseconds. */
const wave = (times: number, strength: number) =>
  Array.from({ length: times * 5 }, (_, i): [number, number, number] => [Math.floor(i / 5) % 2 ? -strength : strength, 0, 0]);
const still = (length: number) => Array.from({ length }, (): [number, number, number] => [0, 0, 0]);

test("a phone moved hard to and fro was shaken once", () => {
  expect(count(wave(4, 20))).toBe(1);
});

test("one long shake counts once, and the next after a rest counts again", () => {
  expect(count(wave(9, 20))).toBe(1);
  expect(count([...wave(5, 20), ...still(80), ...wave(5, 20)])).toBe(2);
});

test("walking, a bump and a single swing are no shake", () => {
  expect(count(wave(30, 8))).toBe(0);
  expect(count([...still(5), [40, 0, 0], ...still(20)])).toBe(0);
  expect(count([...wave(1, 25), ...still(60), ...wave(1, 25)])).toBe(0);
});

test("bumps in the same direction are no shake", () => {
  const bump: [number, number, number][] = [[25, 0, 0], ...still(5)];
  expect(count([...bump, ...bump, ...bump, ...bump, ...bump])).toBe(0);
});

test("a shake hides the amounts, the next one shows them again", () => {
  let moved = (_: Partial<DeviceMotionEvent>) => {};
  const ended = vi.fn();
  vi.stubGlobal("addEventListener", (_: string, heard: typeof moved) => { moved = heard; });
  vi.stubGlobal("removeEventListener", ended);
  let at = 5_000;
  const shake = () => { at += 3_000; for (const [x, y, z] of wave(5, 20)) moved({ acceleration: { x, y, z }, timeStamp: (at += 20) }); };
  const stop = shakes.followShakes();
  moved({ acceleration: null, timeStamp: at });
  expect(state.hide).toBe(false);
  shake();
  expect([state.hide, state.toast]).toEqual([true, "Die Beträge sind verborgen."]);
  shake();
  expect([state.hide, state.toast]).toEqual([false, "Die Beträge sind wieder zu sehen."]);
  stop();
  expect(ended).toHaveBeenCalledWith("devicemotion", moved);
});
