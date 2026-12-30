import { t } from "./i18n.ts";
import { setOnDevice, state } from "./state.ts";
import { say } from "./store.ts";

interface Force { x: number; y: number; z: number }

/** How hard a swing has to be, in m/s². Walking and laying the phone down stay below it. */
const HARD = 13;
const TURNS = 3;
/** The turns have to come within this time, and a new shake needs as long a rest before it. */
const WITHIN = 800;

/** Hears the readings of one phone and says at which of them it was shaken: moved hard to and fro. */
export function shakeOf() {
  let way: Force | undefined;
  let last = -Infinity;
  let turns: number[] = [];
  let done = false;
  return (now: Force, at: number) => {
    if (Math.hypot(now.x, now.y, now.z) < HARD) return false;
    if (at - last > WITHIN) { way = undefined; turns = []; done = false; }
    last = at;
    if (way && way.x * now.x + way.y * now.y + way.z * now.z < 0) turns = [...turns.filter((t) => at - t < WITHIN), at];
    way = now;
    if (done || turns.length < TURNS) return false;
    done = true;
    return true;
  };
}

type Asking = { requestPermission?: () => Promise<PermissionState> };
/** An iPhone hands out its movements only after a question, and only a tap may bring that up. */
export const askForMotion = () => (globalThis.DeviceMotionEvent as Asking | undefined)?.requestPermission?.().catch(() => undefined);

/** Shaking the phone hides the amounts and shows them again. Gives back how to stop listening. */
export function followShakes() {
  const heard = shakeOf();
  const moved = ({ acceleration: a, timeStamp }: DeviceMotionEvent) => {
    if (!a || !heard({ x: a.x ?? 0, y: a.y ?? 0, z: a.z ?? 0 }, timeStamp)) return;
    setOnDevice({ hide: !state.hide });
    navigator.vibrate?.(40);
    say(state.hide ? t("The amounts are hidden.") : t("The amounts are visible again."));
  };
  addEventListener("devicemotion", moved);
  return () => removeEventListener("devicemotion", moved);
}
