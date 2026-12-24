const KEY = "cointriumph-passkey";
const pack = (b: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(b)));
const unpack = (s: string) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));
const random = (n: number) => crypto.getRandomValues(new Uint8Array(n));

/** The browser only asks for a finger or a face on an encrypted address and where the device has a reader. */
export const canAsk = async () => window.isSecureContext && !!window.PublicKeyCredential && PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable();

/** Ties the lock to this device. Resolves to whether the user went through with it. */
export async function remember(name: string) {
  const made = await navigator.credentials.create({ publicKey: {
    challenge: random(32), rp: { name: "CoinTriumph" }, user: { id: random(16), name: name || "CoinTriumph", displayName: name || "CoinTriumph" },
    pubKeyCredParams: [{ type: "public-key", alg: -7 }, { type: "public-key", alg: -257 }],
    authenticatorSelection: { authenticatorAttachment: "platform", userVerification: "required" },
  } }).catch(() => null);
  if (!made) return false;
  localStorage.setItem(KEY, pack((made as PublicKeyCredential).rawId));
  return true;
}
/** Asks for the finger or the face. */
export async function recognise() {
  const id = localStorage.getItem(KEY);
  const known = id && (await navigator.credentials.get({ publicKey: { challenge: random(32), userVerification: "required", allowCredentials: [{ type: "public-key", id: unpack(id) }] } }).catch(() => null));
  return !!known;
}
