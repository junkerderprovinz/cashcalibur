import { language, t } from "./i18n.ts";
import { NAMES } from "./languages/names.ts";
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
  if (!window.isSecureContext) return say(t("Notifications only arrive when you open CashCalibur over https."));
  if (!("Notification" in window) || !navigator.serviceWorker) return;
  if ((await Notification.requestPermission()) !== "granted") return say(t("Your browser doesn't allow notifications. You can allow them in its settings."));
  await signUp().catch(() => say(t("This device couldn't be signed up for notifications.")));
}

/** Whether the message about the review of this month was tapped. The service worker leaves a note of it, which counts once, since an address alone can come from any website. */
export const wasTapped = async (month: string) => "caches" in window && (await caches.open("tapped")).delete(`/${month}`);

/** Messages arrive while no page is open, so the service worker finds here which language to write them in, and the names that are stored in German. */
export const tellLanguage = async () => { if ("caches" in window) await (await caches.open("language")).put("/", Response.json({ language, names: NAMES })); };

/** Signing out, a new password and a restored backup all make the server forget its devices, so an allowed one signs up again after each of them. */
export function keepHearing() {
  if ("Notification" in window && Notification.permission === "granted" && navigator.serviceWorker) void signUp().catch(() => undefined);
}
