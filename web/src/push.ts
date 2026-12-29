import { say } from "./store.ts";
import { ask } from "./wire.ts";

const bytes = (key: string) => Uint8Array.from(atob(key.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
const same = (a: ArrayBuffer | null, b: Uint8Array) => !!a && new Uint8Array(a).join() === b.join();

async function signUp() {
  const worker = await navigator.serviceWorker.ready;
  const { key } = await ask<{ key: string }>("GET", "push");
  const known = await worker.pushManager.getSubscription();
  // The key belongs to the server, and the browser takes one of another server only after the old subscription is gone.
  if (known && !same(known.options.applicationServerKey, bytes(key))) await known.unsubscribe();
  const device = await worker.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytes(key) });
  await ask("PUT", "push", device.toJSON());
}

/** Lets this device receive messages. The browser asks for that only right after a tap, so it is called when somebody switches one on. */
export async function hearNews() {
  if (!window.isSecureContext) return say("Mitteilungen kommen nur an, wenn du CashCalibur über https öffnest.");
  if (!("Notification" in window) || !navigator.serviceWorker) return;
  if ((await Notification.requestPermission()) !== "granted") return say("Dein Browser lässt keine Mitteilungen zu. Du kannst sie in seinen Einstellungen erlauben.");
  await signUp().catch(() => say("Dieses Gerät ließ sich nicht für Mitteilungen anmelden."));
}

/** Whether the message about the review of this month was tapped. The service worker leaves a note of it, which counts once, since an address alone can come from any website. */
export const wasTapped = async (month: string) => "caches" in window && (await caches.open("tapped")).delete(`/${month}`);

/** Signing out, a new password and a restored backup all make the server forget its devices, so an allowed one signs up again after each of them. */
export function keepHearing() {
  if ("Notification" in window && Notification.permission === "granted" && navigator.serviceWorker) void signUp().catch(() => undefined);
}
