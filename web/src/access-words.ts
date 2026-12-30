import { componentText, signInTileTextEn, type SignInReauthText, type SignInRemoved, type SignInText, type SignInTileText } from "@glimstone/core";
import { sentence } from "./refusals.ts";

const words = componentText("de");
const { show, hide, confirm: confirmPassword, again, mismatch } = words.passwordField;
const failed = sentence("internal");
const back = "Zurück";
const cancel = "Abbrechen";
const close = "Schließen";
const shortHint = "Unter {min} Zeichen. Das geht, ein längeres Passwort ist aber schwerer zu erraten.";
const newPassword = "Neues Passwort";
const setPassword = "Passwort setzen";
const signInAgain = sentence("signInAgain");

const errors: Record<string, string> = {
  offline: sentence("offline"),
  signInFirst: sentence("signed_out"),
  notFound: sentence("not_found"),
  host_unknown: sentence("host_unknown"),
  notOwner: sentence("owner_only"),
  wrongPassword: sentence("wrong_password"),
  passwordTaken: sentence("password_taken"),
  passwordNeeded: "Solange hier noch jemand dabei ist, brauchen alle ein Passwort.",
  passwordMissing: sentence("password_missing"),
  passwordLong: sentence("password_too_long"),
  nameInvalid: "Der Name ist zu lang.",
  setPasswordFirst: "Setz dafür zuerst ein Passwort.",
  throttled: "Zu viele Versuche. In {retry} Sekunden geht es weiter.",
  throttledLong: "Zu viele Versuche. In {retry} Minuten geht es weiter.",
  wrongCode: "Der Code stimmt nicht. Nimm den, den deine App gerade zeigt.",
  stepExpired: "Das hat zu lange gedauert. Melde dich bitte noch einmal an.",
  setupExpired: "Das hat zu lange gedauert. Fang bitte noch einmal an.",
  twoFactorOn: "Die Zwei-Faktor-Authentifizierung ist schon an.",
  twoFactorOff: "Die Zwei-Faktor-Authentifizierung ist schon aus.",
  resetRefused: "Der Code stimmt nicht oder ist abgelaufen.",
  signInAgain,
  confirmOff: signInAgain,
  cancelled: "Es wurde kein Passkey angelegt.",
  passkeyExists: "Dieses Gerät hat schon einen Passkey für CashCalibur.",
  passkeyRefused: "Der Passkey hat nicht geklappt. Versuch es noch einmal oder nimm dein Passwort.",
  passkeyUnknown: "Diesen Passkey kenne ich nicht. Nimm bitte dein Passwort.",
  passkeysUnavailable: "Unter dieser Adresse gehen keine Passkeys.",
};
/** Told once somebody has chosen a short password with an invitation. */
export const SHORT = "Dein Passwort ist ziemlich kurz. Ein längeres wäre schwerer zu erraten.";
/** Told at the sign-in to whoever comes from an invitation that counts no more. */
export const USED_LINK = `${sentence("invitation_gone")} Hast du schon ein Passwort, melde dich damit an. Sonst lass dir einen neuen Link schicken.`;
export const REFUSED = { errors, failed };

export const CARD: SignInText = {
  password: "Passwort", name: "Name", signIn: "Anmelden", signingIn: "Wird angemeldet", passkey: "Mit Passkey anmelden", forgot: "Passwort vergessen?", back,
  code: "Code aus deiner Authenticator-App", codeHint: "Handy nicht da? Dann nimm einen deiner Wiederherstellungscodes.", codeInvalid: "Der Code stimmt nicht.",
  resetCode: "Wiederherstellungscode oder Code aus dem Log", resetCodePlaceholder: "",
  resetCodeTip: "Hast du keinen Wiederherstellungscode mehr, nimm den Code, der gerade ins Log geschrieben wurde. In Unraid öffnest du den Reiter Docker, klickst auf das Symbol von CashCalibur und dann auf Logs. Woanders zeigt dir docker logs den Code. Er gilt zehn Minuten. Zurücksetzen lässt sich so nur das Passwort, mit dem CashCalibur eingerichtet wurde.",
  resetRejected: "Der Code stimmt nicht oder gilt nicht mehr. Ist der aus dem Log abgelaufen, steht dort jetzt ein neuer.",
  newPassword, confirmPassword, setPassword, saving: "Wird gespeichert", mismatch, shortHint, failed, show, hide,
};

/** What a new password has cost. */
export function afterReset({ passkeys, twoFactor }: Pick<SignInRemoved, "passkeys" | "twoFactor">) {
  const gone = [
    ...(twoFactor ? ["Die Zwei-Faktor-Authentifizierung ist aus."] : []),
    ...(passkeys ? [passkeys > 1 ? `Deine ${passkeys} Passkeys sind gelöscht.` : "Dein Passkey ist gelöscht."] : []),
  ];
  return ["Alle anderen Geräte sind abgemeldet.", ...gone, ...(gone.length ? ["Unter Einstellungen > Sperre kannst du das wieder einrichten."] : [])].join(" ");
}

const afterTenMinutes = (what: string) => `Für einen neuen Passkey, ${what} darf deine Anmeldung höchstens zehn Minuten alt sein. Ist sie älter, reicht hier dein Passwort. Hast du die Zwei-Faktor-Authentifizierung an, kommt noch ein Code dazu. Schaltest du das aus, musst du dich dafür ab- und wieder anmelden.`;
const codesText = "Jeder Code gilt einmal und ersetzt ein vergessenes Passwort oder ein fehlendes Handy. Du siehst sie nur jetzt, also bewahr sie gut auf, zum Beispiel in deinem Passwortmanager.";
export const TILE: SignInTileText = {
  // The parts for services, tokens and accounts are never drawn here.
  ...signInTileTextEn,
  cancel, close, confirm: "Bestätigen", copy: "Kopieren", copied: "Kopiert.", back, save: "Speichern", remove: "Entfernen", show, hide, confirmPassword, again, mismatch, failed, errors,
  needsPassword: { title: "Das geht, sobald du ein Passwort gesetzt hast." },
  password: {
    ...signInTileTextEn.password,
    title: "Passwort", state: "Passwort", set: "Gesetzt", none: "Noch kein Passwort", change: "Ändern", add: setPassword, current: "Aktuelles Passwort", next: newPassword, save: "Passwort speichern", shortHint,
    hint: "Ab {min} Zeichen ist es schwer zu erraten. Wenn du es änderst, werden alle anderen Geräte abgemeldet.",
    openHint: "Ohne Passwort kommt jeder in deinem Netz an deine Konten.",
    saved: "Das Passwort ist gespeichert. Alle anderen Geräte sind abgemeldet.",
    first: "Das Passwort ist gesetzt. Ab jetzt fragt CashCalibur danach.",
    shortSaved: "Ein längeres wäre schwerer zu erraten.",
    wrongCurrent: "Das aktuelle Passwort stimmt nicht.",
    remove: "Passwort entfernen", removeTitle: "Passwort entfernen?",
    removeText: "Ohne Passwort kommt jeder in deinem Netz an deine Konten, und alles, was CashCalibur speichert, lässt sich wieder lesen, auch jede neue Sicherung.",
    removeGoes: "Das passiert dabei auch:",
    goes: { ...signInTileTextEn.password.goes, twoFactor: "Die Zwei-Faktor-Authentifizierung geht mit aus.", passkeys: { one: "{count} Passkey wird mit gelöscht.", other: "{count} Passkeys werden mit gelöscht." } },
    removed: "Das Passwort ist weg. CashCalibur öffnet sich wieder ohne Anmeldung.",
  },
  askPassword: {
    title: "Nachfrage bei Änderungen", label: "Bei Änderungen nach dem Passwort fragen",
    hint: "Vor heiklen Änderungen fragt CashCalibur nach deinem Passwort.",
    when: afterTenMinutes("die Zwei-Faktor-Authentifizierung, neue Wiederherstellungscodes und das Einspielen einer Sicherung"),
    on: "CashCalibur fragt vor heiklen Änderungen nach deinem Passwort.",
    off: "CashCalibur fragt nicht mehr. Für heikle Änderungen musst du dich dann neu anmelden.",
  },
  twoFactor: {
    title: "Zwei-Faktor-Authentifizierung", state: "Status", on: "An", none: "Noch nicht eingerichtet", setUp: "Einrichten",
    hint: "Nach dem Passwort fragt CashCalibur noch nach einem Code aus einer App auf deinem Handy.",
    codesLeft: "Wiederherstellungscodes", codesLeftValue: { one: "noch {count}", other: "noch {count}" }, newCodes: "Neue Codes", turnOff: "Ausschalten",
    setupTitle: "Zwei-Faktor einrichten",
    qr: "QR-Code für deine Authenticator-App", key: "Zum Abtippen", code: "Code aus der App", offCode: "Code aus der App oder ein Wiederherstellungscode", confirm: "Einschalten", sixDigits: "Der Code hat sechs Ziffern.",
    codesTitle: "Wiederherstellungscodes", codesText,
    copyCodes: "Alle kopieren", codesSaved: "Habe ich gesichert", turnedOn: "Die Zwei-Faktor-Authentifizierung ist an.", newCodesReady: "Die neuen Codes gelten, die alten nicht mehr.",
    offTitle: "Ausschalten?", offText: "Gib einen Code aus deiner App oder einen deiner Wiederherstellungscodes ein. Danach reicht wieder das Passwort allein.", offConfirm: "Ausschalten", turnedOff: "Die Zwei-Faktor-Authentifizierung ist aus. Dein Passwort reicht wieder.",
  },
  passkeys: {
    title: "Passkeys", hint: "Damit meldest du dich mit Fingerabdruck, Gesicht oder der PIN deines Geräts an. Dein Passwort gilt weiter.",
    add: "Passkey hinzufügen", addTitle: "Passkey hinzufügen", none: "Noch kein Passkey", created: "Hinzugefügt am {when}", used: "Zuletzt benutzt am {when}", never: "Noch nie benutzt",
    here: "gilt unter dieser Adresse", other: "gilt nur unter {address}", synced: "auf deinen Geräten abgeglichen",
    rename: "Umbenennen", renameTitle: "Passkey umbenennen", renamed: "Der Passkey hat einen neuen Namen.",
    removeText: "Mit {name} kannst du dich danach nicht mehr anmelden. Dein Passwort gilt weiter.", removed: "Der Passkey ist gelöscht.", added: "Der Passkey ist da.",
    name: "Name", nameHint: "Daran erkennst du das Gerät später wieder.", fallbackName: "Passkey", continue: "Weiter",
    unavailableTitle: "Hier geht kein Passkey", unavailable: "Passkeys gehen nur über https und unter einem Namen statt einer IP. Öffne CashCalibur so, dann kannst du hier einen anlegen.",
  },
  sessions: {
    title: "Sitzungen", hint: "Alle Geräte, auf denen du gerade angemeldet bist.", current: "Dieses Gerät", end: "Abmelden", endOthers: "Alle anderen abmelden",
    ended: "Das Gerät ist abgemeldet.", othersEnded: "Alle anderen Geräte sind abgemeldet.", from: "von {from}", seen: "zuletzt am {when}", on: "{browser} auf {os}", browser: "Unbekanntes Gerät",
  },
  services: { ...signInTileTextEn.services, missing: "Es fehlt noch ein Name." },
  via: { ...signInTileTextEn.via, password: "Passwort", passkey: "Passkey" },
};

/** The same for somebody whose new password takes this many passkeys along. */
export const losing = (text: SignInTileText, passkeys: number): SignInTileText => (!passkeys ? text : {
  ...text,
  password: {
    ...text.password,
    hint: `${text.password.hint} ${passkeys > 1 ? `Deine ${passkeys} Passkeys werden` : "Dein Passkey wird"} dabei gelöscht.`,
    saved: `Das Passwort ist gespeichert. ${afterReset({ passkeys, twoFactor: false })}`,
  },
});

/** The same once there is somebody to share an account with. */
export const SHARING: SignInTileText = { ...TILE, askPassword: { ...TILE.askPassword, when: afterTenMinutes("die Zwei-Faktor-Authentifizierung, neue Wiederherstellungscodes, das Einspielen einer Sicherung und das Teilen deiner Konten") } };

/** For whoever was invited, since only the owner can take the password away or restore a backup, and has codes that open the data. */
export const INVITED: SignInTileText = { ...TILE, twoFactor: { ...TILE.twoFactor, codesText: "Fehlt dir einmal das Handy, meldet dich jeder dieser Codes einmal an. Du siehst sie nur jetzt, also bewahr sie gut auf, zum Beispiel in deinem Passwortmanager." }, askPassword: { ...TILE.askPassword, when: afterTenMinutes("die Zwei-Faktor-Authentifizierung, neue Wiederherstellungscodes und das Teilen deiner Konten") }, password: { ...TILE.password, removeText: "Das darf nur, wer CashCalibur eingerichtet hat. Dein Passwort kannst du aber jederzeit ändern.", removeGoes: "Für dich bleibt alles beim Alten:", goes: { ...TILE.password.goes, twoFactor: "Die Zwei-Faktor-Authentifizierung bleibt an.", passkeys: { one: "{count} Passkey bleibt.", other: "{count} Passkeys bleiben." } } } };

export const REAUTH: SignInReauthText = {
  title: "Dein Passwort, bitte", text: "Deine Anmeldung ist schon eine Weile her. Mit deinem Passwort geht es gleich weiter.", password: "Passwort", confirm: "Weiter", cancel, close, show, hide,
  wrong: errors.wrongPassword, off: errors.confirmOff,
  throttled: "Zu viele Versuche. Warte eine Minute und versuch es dann noch einmal.",
  // The window says this after too many tries as well.
  failed: "Das hat nicht geklappt. Warte kurz und versuch es dann noch einmal.",
};

/** The same question where a code of the second factor goes with the password. */
export const WITH_CODE = {
  text: "Deine Anmeldung ist schon eine Weile her. Mit deinem Passwort und einem Code geht es gleich weiter.",
  code: TILE.twoFactor.offCode, wrong: errors.wrongCode,
  throttled: "Zu viele falsche Codes. Warte eine Viertelstunde und versuch es dann noch einmal.",
};

/** Offered right after a new password. */
export const OFFER = {
  had: "Deine alten Wiederherstellungscodes gelten weiter, bis du neue erstellst. Kennt sie sonst niemand, kannst du sie behalten.",
  none: "Du hast gerade keine Wiederherstellungscodes. Mit einem davon kommst du auch dann an deine Daten, wenn du das Passwort vergisst oder dein Handy fehlt.",
  again: "Neue Codes erstellen", later: "Später",
};
/** The way to a new key, for when somebody may know the old password. */
export const RENEW = {
  known: "Jemand kennt vielleicht mein altes Passwort",
  text: "CashCalibur macht erst eine Sicherung und verschlüsselt dann alles mit einem neuen Schlüssel. So lange ist die App zu, meist nur ein paar Minuten. Danach bekommst du fünf neue Codes, und die alten gelten nicht mehr. Sicherungen, die du woanders aufbewahrst, öffnest du weiterhin mit dem alten Passwort.",
  start: "Neu verschlüsseln",
  done: "Alles ist neu verschlüsselt. Deine alten Codes gelten nicht mehr, deshalb bekommst du hier fünf neue.",
  failed: "Das Verschlüsseln hat nicht geklappt. Deine Daten sind alle da, und der bisherige Schlüssel gilt weiter.",
};
export const KEY = {
  ...words.encryptionCard,
  codesHintAll: "Jeder Code gilt einmal. Nimm einen, wenn du dein Passwort vergessen hast, wenn das Handy mit deiner Authenticator-App fehlt oder wenn du deine Daten auf einem anderen Server öffnen willst.",
  codesTextAll: codesText,
};
