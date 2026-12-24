import { SignInCard, type SignInText } from "@glimstone/solid";
import { Show, createSignal, onCleanup, onMount } from "solid-js";
import { recognise } from "./curtain.ts";
import { Glyph } from "./glyph.tsx";
import { sentence } from "./refusals.ts";
import { AGAIN, forget, set, setOnDevice, state, sync } from "./state.ts";
import { Action, go } from "./ui.tsx";
import { ask, type Refused } from "./wire.ts";

const WORDS: SignInText = {
  password: "Passwort", signIn: "Anmelden", signingIn: "Wird angemeldet", passkey: "Mit Passkey anmelden", forgot: "Passwort vergessen?", code: "Code", codeHint: "", codeInvalid: "Der Code stimmt nicht.", back: "Zurück",
  resetCode: "Code", name: "Name", resetCodeTip: "", newPassword: "Neues Passwort", confirmPassword: "Noch einmal", setPassword: "Passwort setzen", saving: "Wird gespeichert", mismatch: "Die Passwörter sind verschieden.",
  shortHint: "Ab {min} Zeichen ist es sicherer.", resetRejected: "Der Code stimmt nicht.", failed: "Das hat nicht geklappt. Versuch es bitte noch einmal.", show: "Passwort zeigen", hide: "Passwort verbergen",
};
/** How the device appears in the list of sign-ins. */
export const device = () => navigator.userAgent.match(/Android|iPhone|iPad|Windows|Macintosh|Linux/)?.[0] ?? "Browser";
const answer = (run: Promise<unknown>) => run.then(async () => { forget(); await sync(); return { ok: true }; }, (e: Refused) => ({ error: sentence(e.code) }));

const Mark = () => <Glyph name="IconWallet" size={96} />;
export const SignIn = () => <SignInCard class="gate" logo={<Mark />} appName="CoinTriumph" text={WORDS} autoFocus onSignIn={({ password }) => answer(ask("POST", "session", { password, device: device() }))} />;
/** Where the link of an invitation leads. The password chosen here belongs to the invited person alone. */
export const Invitation = (props: { code: string }) => (
  <SignInCard
    class="gate" logo={<Mark />} appName="CoinTriumph" autoFocus note="Such dir ein Passwort aus. Damit meldest du dich künftig an." text={{ ...WORDS, signIn: "Einladung annehmen" }}
    onSignIn={async ({ password }) => { const said = await answer(ask("POST", "invitation", { code: props.code, password, device: device() })); if ("ok" in said) go("uebersicht"); return said; }}
  />
);

export function Offline() {
  const again = setInterval(() => void sync(), AGAIN);
  onCleanup(() => clearInterval(again));
  return (
    <div class="start glim-hue">
      <div class="start-body"><span class="mark"><Glyph name="IconCloud" size={36} /></span><h1>Der Server antwortet nicht.</h1><p class="said">Läuft er, und bist du in seinem Netz?</p></div>
      <div class="start-foot"><Action label="Noch einmal versuchen" glyph="IconRefresh" main wide onClick={() => void sync()} /></div>
    </div>
  );
}

/** Without a password the server only answers under addresses that nobody outside can point at it. */
export const Stranger = () => (
  <div class="start glim-hue">
    <div class="start-body"><span class="mark"><Glyph name="IconTabSecurity" size={36} /></span><h1>Hier fehlt noch ein Passwort.</h1><p class="said">Öffne CoinTriumph einmal über die Adresse in deinem Heimnetz, zum Beispiel über die IP des Servers, und setz unter Einstellungen &gt; Sperre ein Passwort. Danach geht es auch unter {location.hostname}.</p></div>
    <div class="start-foot"><Action label="Noch einmal versuchen" glyph="IconRefresh" main wide onClick={() => void sync()} /></div>
  </div>
);

const AWAY = 60_000;
/** Lies over the app until the finger or the face was recognised, also after it was away for a while. */
export function Curtain() {
  const [shut, setShut] = createSignal(state.lock);
  let left = 0;
  const lift = async () => { if (await recognise()) setShut(false); };
  const turned = () => {
    if (document.hidden) left = Date.now();
    else if (state.lock && Date.now() - left > AWAY) setShut(true);
  };
  onMount(() => { document.addEventListener("visibilitychange", turned); if (shut()) void lift(); });
  onCleanup(() => document.removeEventListener("visibilitychange", turned));
  const byPassword = async () => {
    // Without the server nobody is signed out, so the lock has to stay.
    await ask("DELETE", "session").then(() => setOnDevice({ lock: false }), () => undefined);
    forget();
    set({ stage: "loading" });
    void sync();
  };
  return (
    <Show when={shut() && state.lock}>
      <div class="curtain start glim-hue">
        <div class="start-body"><span class="mark"><Glyph name="IconTabSecurity" size={36} /></span><h1>CoinTriumph ist gesperrt.</h1></div>
        <div class="start-foot"><Action label="Entsperren" glyph="IconCheck" main wide onClick={() => void lift()} /><Action label="Mit Passwort anmelden" glyph="IconKey" wide onClick={() => void byPassword()} /></div>
      </div>
    </Show>
  );
}
