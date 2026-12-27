import { signInCardHandlers, type SignInAnswer, type SignInRemoved } from "@glimstone/core";
import { Button, SignInCard, SignInReauthWindow } from "@glimstone/solid";
import { For, Show, createResource, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { Portal } from "solid-js/web";
import { CARD, REAUTH, REFUSED, SHORT, USED_LINK, afterReset } from "./access-words.ts";
import { accept, invitee, question, signIn, unlock } from "./access.ts";
import { byPassword, holdOpen, mayPass, recognise, signedIn } from "./curtain.ts";
import { Glyph } from "./glyph.tsx";
import { AGAIN, enter, setOnDevice, signOut, state, sync } from "./state.ts";
import { say } from "./store.ts";
import { Action, go } from "./ui.tsx";

/** Set while somebody is here because of an invitation that counts no more. */
const [usedLink, setUsedLink] = createSignal(false);

const Mark = () => <img src="/icons/logo.svg" alt="" width="96" height="96" />;
const comeIn = () => { signedIn(); return enter(); };
export function SignIn() {
  const [offer] = createResource(async () => { const said = await signIn.options(); return said.ok ? said.value : undefined; });
  const [removed, setRemoved] = createSignal<SignInRemoved>();
  const card = signInCardHandlers(signIn, { words: REFUSED, onSignedIn: () => undefined, onReset: setRemoved });
  const inside = async (said: SignInAnswer) => { if (said.ok) await comeIn(); return said; };
  onCleanup(() => setUsedLink(false));
  return (
    <SignInCard
      class="gate" logo={<Mark />} appName="CoinRealm" text={CARD} note={usedLink() ? USED_LINK : undefined} autoFocus reset minPassword={offer()?.minPassword}
      onSignIn={(typed) => card.onSignIn(typed).then(inside)} onPasskeyOffer={offer()?.passkeys ? (signal) => card.onPasskeyOffer(signal).then(inside) : undefined}
      onAskCode={card.onAskCode} onSetPassword={card.onSetPassword}
      step={<Show when={removed()}>{(gone) => <ResetDone removed={gone()} />}</Show>}
    />
  );
}
/** Whoever signs in with a passkey next has to know that it is gone. */
const ResetDone = (props: { removed: SignInRemoved }) => (
  <div class="glim-signin-form">
    <p class="glim-signin-note" role="status"><b>Dein neues Passwort ist gesetzt.</b> {afterReset(props.removed)}</p>
    <Button label="Weiter" labelKey="next" tone="accent" onClick={() => void comeIn()} />
  </div>
);
/** A server on another machine lacks what kept its key, so it needs the password once before it can show the sign-in. */
export function Moved() {
  const again = setInterval(() => void sync(), AGAIN);
  onCleanup(() => clearInterval(again));
  return (
    <SignInCard
      class="gate" logo={<Mark />} appName="CoinRealm" autoFocus note="CoinRealm läuft jetzt auf einem anderen Server und kann deine Daten dort noch nicht öffnen. Gib einmal dein Passwort ein oder einen der Codes, die du dir unter Verschlüsselung gesichert hast."
      text={{ ...CARD, password: "Passwort oder Wiederherstellungscode", signIn: "Daten öffnen", signingIn: "Wird geöffnet" }} labelKeys={{ signIn: "unlock" }} onSignIn={({ password }) => unlock(password)}
    />
  );
}
/** Where the link of an invitation leads. The password chosen here belongs to the invited person alone. */
export function Invitation(props: { code: string }) {
  const [name] = createResource(() => props.code, invitee);
  const note = () => `${name() ? `Hallo ${name()}, such` : "Such"} dir ein Passwort aus. Damit meldest du dich künftig an.`;
  return (
    <SignInCard
      class="gate" logo={<Mark />} appName="CoinRealm" autoFocus note={note()} text={{ ...CARD, signIn: "Einladung annehmen" }}
      onSignIn={async ({ password }) => {
        const said = await accept(props.code, password);
        if ("ok" in said) {
          go("uebersicht");
          if (said.short) say(SHORT);
        } else if (said.gone) {
          setUsedLink(state.stage !== "ready");
          go("uebersicht");
          say(said.error);
        }
        return said;
      }}
    />
  );
}

/** Only a new start leads to the sign-in of a proxy in front of the server. It needs the kept page, or the browser would show an error of its own. */
const retry = () => { if (navigator.serviceWorker?.controller) location.reload(); else void sync(); };
const Again = () => <Action label="Noch einmal versuchen" glyph="IconRefresh" main wide onClick={retry} />;
const Start = (props: { glyph: string; title: string; said?: string; children: JSX.Element }) => (
  <div class="app">
    <div class="start glim-hue">
      <div class="start-body"><span class="mark"><Glyph name={props.glyph} size={36} /></span><h1>{props.title}</h1><Show when={props.said}><p class="said">{props.said}</p></Show></div>
      <div class="start-foot">{props.children}</div>
    </div>
  </div>
);

export function Offline() {
  const again = setInterval(() => void sync(), AGAIN);
  onCleanup(() => clearInterval(again));
  return <Start glyph="IconCloud" title="Der Server antwortet nicht." said="Läuft er, und bist du in seinem Netz?"><Again /></Start>;
}

/** Without a password the server only answers under addresses that nobody outside can point at it. */
export const Stranger = () => (
  <Start
    glyph="IconTabSecurity" title="Hier fehlt noch ein Passwort."
    said={`Öffne CoinRealm einmal über die Adresse in deinem Heimnetz, zum Beispiel über die IP des Servers, und setz unter Einstellungen > Sperre ein Passwort. Danach geht es auch unter ${location.hostname}.`}
  ><Again /></Start>
);

/** Asks for the password before a sensitive change, on any page and above any window. */
export function Reauth() {
  const asked = [signIn, question];
  const drop = () => { for (const api of asked) api.reauth.cancel(); };
  onMount(() => addEventListener("hashchange", drop));
  onCleanup(() => { removeEventListener("hashchange", drop); drop(); });
  return <For each={asked}>{(api) => <SignInReauthWindow api={api} text={REAUTH} />}</For>;
}

const AWAY = 60_000;
/** Lies over the app until the finger or the face was recognised, also after it was away for a while. */
export function Curtain() {
  const [shut, setShut] = createSignal(state.lock && !mayPass());
  let left = 0;
  const lift = async () => { if (await recognise()) setShut(false); };
  const turned = () => {
    if (document.hidden) left = Date.now();
    else if (state.lock && Date.now() - left > AWAY) setShut(true);
  };
  onMount(() => { document.addEventListener("visibilitychange", turned); if (shut()) void lift(); });
  onCleanup(() => document.removeEventListener("visibilitychange", turned));
  const toSignIn = async () => {
    byPassword();
    await signOut();
    // Where the password was taken away meanwhile, nobody is asked for one and nothing else could open the curtain.
    if (state.stage === "ready" && !state.locked) setOnDevice({ lock: false });
  };
  return (
    <Show when={shut() && state.lock}>
      <Portal>
        <Shutter>
          <Start glyph="IconTabSecurity" title="CoinRealm ist gesperrt.">
            <Action label="Entsperren" glyph="IconCheck" main wide onClick={() => void lift()} /><Action label="Mit Passwort anmelden" glyph="IconKey" wide onClick={() => void toSignIn()} />
          </Start>
        </Shutter>
      </Portal>
    </Show>
  );
}
/** A modal dialog of the browser keeps the keyboard and a screen reader away from everything behind it, open windows included. */
function Shutter(props: { children: JSX.Element }) {
  let box!: HTMLDialogElement;
  onMount(() => onCleanup(holdOpen(box)));
  // The windows behind it listen for keys as well.
  const key = (e: KeyboardEvent) => { e.stopPropagation(); if (e.key === "Escape") e.preventDefault(); };
  return <dialog ref={box} class="curtain" aria-label="CoinRealm ist gesperrt." on:keydown={key}>{props.children}</dialog>;
}
