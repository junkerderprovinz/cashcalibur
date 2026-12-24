import { say } from "./store.ts";
import { ask } from "./wire.ts";

const bytes = (key: string) => Uint8Array.from(atob(key.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));

async function signUp() {
  const worker = await navigator.serviceWorker.ready;
  const { key } = await ask<{ key: string }>("GET", "push");
  const device = await worker.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytes(key) });
  await ask("PUT", "push", device.toJSON());
}

/** Lets this device receive messages. The browser asks for that only right after a tap, so it is called when somebody switches one on. */
export async function hearNews() {
  if (!window.isSecureContext) return say("Mitteilungen kommen nur an, wenn du CoinTriumph über https öffnest.");
  if (!("Notification" in window) || !navigator.serviceWorker) return;
  if ((await Notification.requestPermission()) !== "granted") return say("Dein Browser lässt keine Mitteilungen zu. Du kannst sie in seinen Einstellungen erlauben.");
  await signUp().catch(() => say("Dieses Gerät ließ sich nicht für Mitteilungen anmelden."));
}

/** Signing out and restoring a backup both make the server forget its devices, so an allowed one signs up at every start. */
export function keepHearing() {
  if ("Notification" in window && Notification.permission === "granted" && navigator.serviceWorker) void signUp().catch(() => undefined);
}
