import { signInTileTextEn, type SignInReauthText, type SignInRemoved, type SignInText, type SignInTileText } from "@glimstone/core";
import { COMPONENTS, plural, t } from "./i18n.ts";
import { sentence } from "./refusals.ts";

const { show, hide, confirm: confirmPassword, again, mismatch } = COMPONENTS.passwordField;
const failed = sentence("internal");
const back = t("Back");
const cancel = t("Cancel");
const close = t("Close");
const shortHint = t("Under {min} characters. That works, but a longer password is harder to guess.");
const newPassword = t("New password");
const setPassword = t("Set a password");
const signInAgain = sentence("signInAgain");

const errors: Record<string, string> = {
  offline: sentence("offline"),
  signInFirst: sentence("signed_out"),
  notFound: sentence("not_found"),
  host_unknown: sentence("host_unknown"),
  notOwner: sentence("owner_only"),
  wrongPassword: sentence("wrong_password"),
  passwordTaken: sentence("password_taken"),
  passwordNeeded: t("As long as someone else is here, everyone needs a password."),
  passwordMissing: sentence("password_missing"),
  passwordLong: sentence("password_too_long"),
  nameInvalid: t("The name is too long."),
  setPasswordFirst: t("Set a password for this first."),
  throttled: t("Too many tries. You can go on in {retry} seconds."),
  throttledLong: t("Too many tries. You can go on in {retry} minutes."),
  wrongCode: t("The code is wrong. Use the one your app is showing right now."),
  stepExpired: t("That took too long. Please sign in again."),
  setupExpired: t("That took too long. Please start again."),
  twoFactorOn: t("Two-factor authentication is already on."),
  twoFactorOff: t("Two-factor authentication is already off."),
  resetRefused: t("The code is wrong or has expired."),
  signInAgain,
  confirmOff: signInAgain,
  cancelled: t("No passkey was created."),
  passkeyExists: t("This device already has a passkey for CashCalibur."),
  passkeyRefused: t("The passkey didn't work. Try again or use your password."),
  passkeyUnknown: t("I don't know this passkey. Please use your password."),
  passkeysUnavailable: t("Passkeys don't work at this address."),
};
/** Told once somebody has chosen a short password with an invitation. */
export const SHORT = t("Your password is quite short. A longer one would be harder to guess.");
/** Told at the sign-in to whoever comes from an invitation that counts no more. */
export const USED_LINK = `${sentence("invitation_gone")} ${t("If you already have a password, sign in with it. Otherwise ask for a new link.")}`;
export const REFUSED = { errors, failed };

export const CARD: SignInText = {
  password: t("Password"), name: t("Name"), signIn: t("Sign in"), signingIn: t("Signing in"), passkey: t("Sign in with a passkey"), forgot: t("Forgot your password?"), back,
  code: t("Code from your authenticator app"), codeHint: t("Phone not at hand? Then use one of your recovery codes."), codeInvalid: t("The code is wrong."),
  resetCode: t("Recovery code or code from the log"), resetCodePlaceholder: "",
  resetCodeTip: t("If you have no recovery code left, use the code that was written to the log a moment ago. In Unraid, open the Docker tab, click the CashCalibur icon and then Logs. Anywhere else, docker logs shows you the code. It's valid for ten minutes. Only the password CashCalibur was set up with can be reset this way."),
  resetRejected: t("The code is wrong or no longer valid. If the one from the log has expired, there's a new one there now."),
  newPassword, confirmPassword, setPassword, saving: t("Saving"), mismatch, shortHint, failed, show, hide,
};

/** What a new password has cost. */
export function afterReset({ passkeys, twoFactor }: Pick<SignInRemoved, "passkeys" | "twoFactor">) {
  const gone = [
    ...(twoFactor ? [t("Two-factor authentication is off.")] : []),
    ...(passkeys ? [plural(passkeys, "Your passkey is deleted.", "Your {n} passkeys are deleted.")] : []),
  ];
  return [t("All other devices are signed out."), ...gone, ...(gone.length ? [t("You can set this up again under Settings > Lock.")] : [])].join(" ");
}

const afterTenMinutes = (what: string) => `${what} ${t("If it's older, your password is enough here. With two-factor authentication on, a code is needed as well. If you switch this off, you have to sign out and back in instead.")}`;
const codesText = t("Each code works once, in place of a forgotten password or a missing phone. You only see them now, so keep them somewhere safe, in your password manager for example.");
export const TILE: SignInTileText = {
  // The parts for services, tokens and accounts are never drawn here.
  ...signInTileTextEn,
  cancel, close, confirm: t("Confirm"), copy: t("Copy"), copied: t("Copied."), back, save: t("Save"), remove: t("Remove"), show, hide, confirmPassword, again, mismatch, failed, errors,
  needsPassword: { title: t("This works once you've set a password.") },
  password: {
    ...signInTileTextEn.password,
    title: t("Password"), state: t("Password"), set: t("Set"), none: t("No password yet"), change: t("Change"), add: setPassword, current: t("Current password"), next: newPassword, save: t("Save password"), shortHint,
    hint: t("It's hard to guess from {min} characters up. When you change it, all other devices are signed out."),
    openHint: t("Without a password, anyone on your network can get to your accounts."),
    saved: t("The password is saved. All other devices are signed out."),
    first: t("The password is set. From now on CashCalibur asks for it."),
    shortSaved: t("A longer one would be harder to guess."),
    wrongCurrent: t("The current password is wrong."),
    remove: t("Remove password"), removeTitle: t("Remove the password?"),
    removeText: t("Without a password, anyone on your network can get to your accounts, and everything CashCalibur stores can be read again, including every new backup."),
    removeGoes: t("This happens as well:"),
    goes: { ...signInTileTextEn.password.goes, twoFactor: t("Two-factor authentication goes off too."), passkeys: { one: t("{count} passkey is deleted too."), other: t("{count} passkeys are deleted too.") } },
    removed: t("The password is gone. CashCalibur opens without a sign-in again."),
  },
  askPassword: {
    title: t("Password check before changes"), label: t("Ask for the password before changes"),
    hint: t("CashCalibur asks for your password before sensitive changes."),
    when: afterTenMinutes(t("A new passkey, two-factor authentication, new recovery codes and restoring a backup need a sign-in from the last ten minutes.")),
    on: t("From now on CashCalibur asks for your password before sensitive changes."),
    off: t("CashCalibur no longer asks. For sensitive changes you then have to sign in again."),
  },
  twoFactor: {
    title: t("Two-factor authentication"), state: t("Status"), on: t("On"), none: t("Not set up yet"), setUp: t("Set up"),
    hint: t("After the password, CashCalibur also asks for a code from an app on your phone."),
    codesLeft: t("Recovery codes"), codesLeftValue: { one: t("{count} left"), other: t("{count} left") }, newCodes: t("New codes"), turnOff: t("Turn off"),
    setupTitle: t("Set up two-factor"),
    qr: t("QR code for your authenticator app"), key: t("To type in"), code: t("Code from the app"), offCode: t("Code from the app or a recovery code"), confirm: t("Turn on"), sixDigits: t("The code has six digits."),
    codesTitle: t("Recovery codes"), codesText,
    copyCodes: t("Copy all"), codesSaved: t("I've saved them"), turnedOn: t("Two-factor authentication is on."), newCodesReady: t("The new codes are valid, the old ones no longer work."),
    offTitle: t("Turn it off?"), offText: t("Enter a code from your app or one of your recovery codes. After that the password alone is enough again."), offConfirm: t("Turn off"), turnedOff: t("Two-factor authentication is off. Your password is enough again."),
  },
  passkeys: {
    title: t("Passkeys"), hint: t("A passkey signs you in with your fingerprint, your face or your device's PIN. Your password still works."),
    add: t("Add a passkey"), addTitle: t("Add a passkey"), none: t("No passkey yet"), created: t("Added {when}"), used: t("Last used {when}"), never: t("Never used"),
    here: t("works at this address"), other: t("only works at {address}"), synced: t("synced across your devices"),
    rename: t("Rename"), renameTitle: t("Rename the passkey"), renamed: t("The passkey has a new name."),
    removeText: t("You can no longer sign in with {name} after this. Your password still works."), removed: t("The passkey is deleted."), added: t("The passkey is ready."),
    name: t("Name"), nameHint: t("This helps you recognise the device later."), fallbackName: t("Passkey"), continue: t("Continue"),
    unavailableTitle: t("Passkeys don't work here"), unavailable: t("Passkeys only work over https and at a name instead of an IP. Open CashCalibur that way and you can create one here."),
  },
  sessions: {
    title: t("Sessions"), hint: t("All the devices you're signed in on right now."), current: t("This device"), end: t("Sign out"), endOthers: t("Sign out all others"),
    ended: t("The device is signed out."), othersEnded: t("All other devices are signed out."), from: t("from {from}"), seen: t("last seen {when}"), on: t("{browser} on {os}"), browser: t("Unknown device"),
  },
  services: { ...signInTileTextEn.services, missing: t("There's no name yet.") },
  via: { ...signInTileTextEn.via, password: t("Password"), passkey: t("Passkey") },
};

/** The same for somebody whose new password takes this many passkeys along. */
export const losing = (text: SignInTileText, passkeys: number): SignInTileText => (!passkeys ? text : {
  ...text,
  password: {
    ...text.password,
    hint: `${text.password.hint} ${plural(passkeys, "Your passkey is deleted in the process.", "Your {n} passkeys are deleted in the process.")}`,
    saved: `${t("The password is saved.")} ${afterReset({ passkeys, twoFactor: false })}`,
  },
});

/** The same once there is somebody to share an account with. */
export const SHARING: SignInTileText = { ...TILE, askPassword: { ...TILE.askPassword, when: afterTenMinutes(t("A new passkey, two-factor authentication, new recovery codes, restoring a backup and sharing your accounts need a sign-in from the last ten minutes.")) } };

/** For whoever was invited, since only the owner can take the password away or restore a backup, and has codes that open the data. */
export const INVITED: SignInTileText = { ...TILE, twoFactor: { ...TILE.twoFactor, codesText: t("If your phone is ever missing, each of these codes signs you in once. You only see them now, so keep them somewhere safe, in your password manager for example.") }, askPassword: { ...TILE.askPassword, when: afterTenMinutes(t("A new passkey, two-factor authentication, new recovery codes and sharing your accounts need a sign-in from the last ten minutes.")) }, password: { ...TILE.password, removeText: t("Only the person who set up CashCalibur can do that. But you can change your password at any time."), removeGoes: t("Everything stays the same for you:"), goes: { ...TILE.password.goes, twoFactor: t("Two-factor authentication stays on."), passkeys: { one: t("{count} passkey stays."), other: t("{count} passkeys stay.") } } } };

export const REAUTH: SignInReauthText = {
  title: t("Your password, please"), text: t("You signed in a while ago. Enter your password to carry on."), password: t("Password"), confirm: t("Continue"), cancel, close, show, hide,
  wrong: errors.wrongPassword, off: errors.confirmOff,
  throttled: t("Too many tries. Wait a minute and try again."),
  // The window says this after too many tries as well.
  failed: t("That didn't work. Wait a moment and try again."),
};

/** The same question where a code of the second factor goes with the password. */
export const WITH_CODE = {
  text: t("You signed in a while ago. Enter your password and a code to carry on."),
  code: TILE.twoFactor.offCode, wrong: errors.wrongCode,
  throttled: t("Too many wrong codes. Wait a quarter of an hour and try again."),
};

/** Offered right after a new password. */
export const OFFER = {
  had: t("Your old recovery codes stay valid until you create new ones. If nobody else knows them, you can keep them."),
  none: t("You have no recovery codes right now. One of them gets you to your data even if you forget the password or your phone is missing."),
  again: t("Create new codes"), later: t("Later"),
};
/** The way to a new key, for when somebody may know the old password. */
export const RENEW = {
  known: t("Someone may know my old password"),
  text: t("CashCalibur makes a backup first and then encrypts everything with a new key. The app is closed until that's done, usually for only a few minutes. After that you get five new codes, and the old ones no longer work. Backups you keep elsewhere still open with the old password."),
  start: t("Encrypt again"),
  done: t("Everything is encrypted again. Your old codes no longer work, so here are five new ones."),
  failed: t("The encryption didn't work. All your data is still there, and the previous key stays valid."),
};
export const KEY = {
  ...COMPONENTS.encryptionCard,
  codesHintAll: t("Each code works once. Use one if you've forgotten your password, if the phone with your authenticator app is missing or if you want to open your data on another server."),
  codesTextAll: codesText,
};
