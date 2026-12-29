const KEY = "cashcalibur-passkey";
const pack = (b: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(b)));
const unpack = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

/** The browser only asks for a finger or a face on an encrypted address and where the device has a reader. */
export const canAsk = async () => window.isSecureContext && !!window.PublicKeyCredential && PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable();

/** Ties the lock to this device. Resolves to whether the user went through with it. */
export async function remember(name: string) {
  const made = await navigator.credentials.create({ publicKey: {
    challenge: random(32), rp: { name: "CashCalibur" }, user: { id: random(16), name: name || "CashCalibur", displayName: name || "CashCalibur" },
    pubKeyCredParams: [{ type: "public-key", alg: -7 }, { type: "public-key", alg: -257 }],
    authenticatorSelection: { authenticatorAttachment: "platform", userVerification: "required" },
  } }).catch(() => null);
  if (!made) return false;
  localStorage.setItem(KEY, pack((made as PublicKeyCredential).rawId));
  return true;
}
/** Puts a page of its own in front of the app, and returns what brings the app back. The app keeps running out of sight, so a sign-in at a bank goes on while somebody looks up the TAN. */
export function cover(draw: (page: HTMLElement) => () => void) {
  const app = document.body;
  const at = document.activeElement as HTMLElement | null;
  // An element forgets where it was scrolled to as soon as it leaves the page.
  const scrolled = [...app.querySelectorAll("*")].filter((el) => el.scrollTop || el.scrollLeft).map((el) => ({ el, top: el.scrollTop, left: el.scrollLeft }));
  const page = document.createElement("body");
  // The app listens for keys on the window.
  page.addEventListener("keydown", (e) => e.stopPropagation());
  document.body = page;
  const clear = draw(page);
  const drawn = [...page.children];
  // Lists and windows of the app hang themselves into whatever body there is.
  const strays = new MutationObserver(() => app.append(...[...page.children].filter((el) => !drawn.includes(el))));
  strays.observe(page, { childList: true });
  return () => {
    strays.disconnect();
    clear();
    document.body = app;
    for (const { el, top, left } of scrolled) el.scrollTo({ top, left, behavior: "instant" });
    at?.focus({ preventScroll: true });
  };
}
let chosen = false;
let proven = false;
/** Somebody at the curtain wants to sign in with the password. That proves nothing until they have. */
export const byPassword = () => { chosen = true; };
export const signedIn = () => { proven = chosen; chosen = false; };
/** Whether the password has taken the place of the finger. It does so once, and the lock stays on. */
export function mayPass() {
  const passes = proven;
  proven = false;
  return passes;
}
/** Asks for the finger or the face. */
export async function recognise() {
  const id = localStorage.getItem(KEY);
  const known = id && (await navigator.credentials.get({ publicKey: { challenge: random(32), userVerification: "required", allowCredentials: [{ type: "public-key", id: unpack(id) }] } }).catch(() => null));
  return !!known;
}
