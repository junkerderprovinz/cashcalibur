import { encryptionBand, signInReauthTextEn, signInTextEn, signInTileTextEn } from "@glimstone/core";
import { expect, test } from "vitest";
import { CARD, INVITED, KEY, OFFER, REAUTH, REFUSED, SHARING, TILE, WITH_CODE, afterReset, losing } from "./access-words.ts";

test("every refusal the sign-in can meet here has a sentence", () => {
  const met = ["wrongPassword", "wrongCode", "throttled", "stepExpired", "setupExpired", "signInAgain", "signInFirst", "confirmOff", "setPasswordFirst", "passwordMissing", "passwordLong", "passwordNeeded", "passwordTaken", "nameInvalid", "passkeyRefused", "passkeyUnknown", "passkeysUnavailable", "twoFactorOn", "twoFactorOff", "resetRefused", "notFound", "offline", "cancelled", "passkeyExists"];
  expect(met.filter((code) => !REFUSED.errors[code as keyof typeof REFUSED.errors])).toEqual([]);
});

const leaves = (value: unknown, path = ""): [string, string][] => (typeof value === "string" ? [[path, value]] : Object.entries(value as object).flatMap(([k, v]) => leaves(v, path ? `${path}.${k}` : k)));
/** Cards the page leaves out, and words that are the same in both languages. */
const UNSEEN = /^(tokens|accounts|arrived|roles|notLocal|services\.(?!missing)|password\.(viaService|goes\.(services|tokens))|via\.(open|token|door))/;
const SAME = ["Name", "Passkeys", "Passkey", "Code", "{name}"];
test("whatever the page draws is German", () => {
  const english = new Set([signInTextEn, signInTileTextEn, signInReauthTextEn].flatMap((t) => leaves(t)).map(([, said]) => said));
  const left = [CARD, TILE, REAUTH].flatMap((t) => leaves(t)).filter(([path, said]) => !UNSEEN.test(path) && english.has(said) && !SAME.includes(said));
  expect(left).toEqual([]);
});

test("its words keep to plain punctuation", () => {
  const shown = [CARD, TILE, REAUTH, KEY, OFFER, WITH_CODE].flatMap((t) => leaves(t)).filter(([path]) => !UNSEEN.test(path));
  expect(shown.filter(([, said]) => /[\u2013\u2014;]/.test(said))).toEqual([]);
});

test("the hint about the password names every change that asks for it", () => {
  for (const text of [TILE, SHARING]) expect(text.askPassword.when).toMatch(/Passkey.*Zwei-Faktor.*Wiederherstellungscodes.*Sicherung/);
  expect(INVITED.askPassword.when).toMatch(/Passkey.*Zwei-Faktor.*Wiederherstellungscodes.*Teilen/);
  expect(INVITED.askPassword.when).not.toMatch(/Sicherung/);
});

test("a reset names only what it took away", () => {
  const nothing = { tokens: 0, passkeys: 0, twoFactor: false, services: 0 };
  expect(afterReset(nothing)).toBe("Alle anderen Geräte sind abgemeldet.");
  expect(afterReset({ ...nothing, passkeys: 1 })).toBe("Alle anderen Geräte sind abgemeldet. Dein Passkey ist gelöscht. Unter Einstellungen > Sperre kannst du das wieder einrichten.");
  expect(afterReset({ ...nothing, passkeys: 3, twoFactor: true })).toBe("Alle anderen Geräte sind abgemeldet. Die Zwei-Faktor-Authentifizierung ist aus. Deine 3 Passkeys sind gelöscht. Unter Einstellungen > Sperre kannst du das wieder einrichten.");
});

test("whoever has passkeys reads what a new password does to them, before and after", () => {
  expect(losing(TILE, 0)).toBe(TILE);
  const [one, many] = [losing(TILE, 1).password, losing(TILE, 3).password];
  expect(one.hint).toBe(`${TILE.password.hint} Dein Passkey wird dabei gelöscht.`);
  expect(many.hint).toBe(`${TILE.password.hint} Deine 3 Passkeys werden dabei gelöscht.`);
  expect(one.saved).toBe("Das Passwort ist gespeichert. Alle anderen Geräte sind abgemeldet. Dein Passkey ist gelöscht. Unter Einstellungen > Sperre kannst du das wieder einrichten.");
  expect(many.saved).toContain("Deine 3 Passkeys sind gelöscht.");
});

test("a key that stays readable is never called safe", () => {
  const band = encryptionBand({ sealed: true, readable: true, codes: 0 }, true, KEY, "CashCalibur");
  expect(band).toMatchObject({ tone: "warn", title: "Der Schlüssel liegt offen" });
});
