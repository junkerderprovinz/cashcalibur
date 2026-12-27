const KEY = "coinrealm-passkey";
const pack = (b: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(b)));
const unpack = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

/** The browser only asks for a finger or a face on an encrypted address and where the device has a reader. */
export const canAsk = async () => window.isSecureContext && !!window.PublicKeyCredential && PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable();

/** Ties the lock to this device. Resolves to whether the user went through with it. */
export async function remember(name: string) {
  const made = await navigator.credentials.create({ publicKey: {
    challenge: random(32), rp: { name: "CoinRealm" }, user: { id: random(16), name: name || "CoinRealm", displayName: name || "CoinRealm" },
    pubKeyCredParams: [{ type: "public-key", alg: -7 }, { type: "public-key", alg: -257 }],
    authenticatorSelection: { authenticatorAttachment: "platform", userVerification: "required" },
  } }).catch(() => null);
  if (!made) return false;
  localStorage.setItem(KEY, pack((made as PublicKeyCredential).rawId));
  return true;
}
/** Shows a dialog that nobody but the app can close, and returns what closes it. A browser that does not know `closedby` closes it on the gesture for going back, even against a refused `cancel`. */
export function holdOpen(box: HTMLDialogElement) {
  const again = () => box.showModal();
  box.setAttribute("closedby", "none");
  box.addEventListener("cancel", (e) => e.preventDefault());
  box.addEventListener("close", again);
  again();
  return () => { box.removeEventListener("close", again); box.close(); };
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
