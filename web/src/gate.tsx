import { signInCardHandlers, type SignInAnswer, type SignInRemoved } from "@glimstone/core";
import { Button, SignInCard, SignInReauthWindow } from "@glimstone/solid";
import { For, Match, Show, Switch, createMemo, createResource, createSignal, onCleanup, onMount, type JSX } from "solid-js";
import { render } from "solid-js/web";
import { CARD, REAUTH, REFUSED, SHORT, USED_LINK, afterReset } from "./access-words.ts";
import { accept, invitee, question, signIn, unlock } from "./access.ts";
import { useBusy } from "./busy.ts";
import { arrival, code, confirmBank, drop } from "./came-back.ts";
import { byPassword, cover, mayPass, recognise, signedIn } from "./curtain.ts";
import { Field } from "./fields.tsx";
import { Glyph } from "./glyph.tsx";
import { sentence } from "./refusals.ts";
import { AGAIN, enter, setOnDevice, signOut, state, sync } from "./state.ts";
import { say } from "./store.ts";
import { Action, go } from "./ui.tsx";

/** Set while somebody is here because of an invitation that counts no more. */
const [usedLink, setUsedLink] = createSignal(false);

const Mark = () => <img src="/icons/logo.svg" alt="" width="96" height="96" />;
const comeIn = () => { signedIn(); return enter(); };
function SignIn() {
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
      class="gate" logo={<Mark />} appName="CoinRealm" autoFocus newPassword note={note()} text={{ ...CARD, signIn: "Einladung annehmen" }}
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
const Start = (props: { glyph: string; title: string; said?: string; body?: JSX.Element; children: JSX.Element }) => (
  <div class="app">
    <div class="start glim-hue">
      <div class="start-body"><span class="mark"><Glyph name={props.glyph} size={36} /></span><h1>{props.title}</h1><Show when={props.said}><p class="said">{props.said}</p></Show>{props.body}</div>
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

/** What a browser shows that came back from a bank and in which nobody is signed in. Only whoever has the app that sent them there can use the code. */
const Code = (props: { onSignIn: () => void }) => (
  <Start glyph="IconLink" title="Jetzt zurück in die App" said="Gib dort diesen Code ein, dann ist deine Bank verbunden." body={
    <>
      <p class="big glim-num">{code()!.replace(/^(\d{3})/, "$1 ")}</p>
      <p class="note warn">Hat dir jemand einen Link zu deiner Bank geschickt? Dann schließ diese Seite und gib den Code niemandem. Ohne ihn wird nichts verbunden.</p>
    </>
  }><Action label="Im Browser anmelden" glyph="IconKey" wide onClick={props.onSignIn} /></Start>
);
/** Stands in front of the app until somebody back from their bank has said whether to connect it. */
function Confirm() {
  const [typed, setTyped] = createSignal("");
  const [wrong, setWrong] = createSignal<string>();
  const { busy, run } = useBusy();
  const enters = () => arrival() === "enter";
  const bank = () => state.consent || "Deine Bank";
  const go = () => run(async () => { setWrong(await confirmBank(code() ?? typed())); });
  return (
    <Start
      glyph="IconLink" title={`${bank()} verbinden?`}
      said={enters() ? "Nach der Zustimmung bei deiner Bank ist eine Seite aufgegangen. Gib hier den Code ein, der dort steht. Ist dort keiner, tipp dort auf Verbinden." : "Bei deiner Bank hat alles geklappt. Tipp auf Verbinden, dann kommen deine Konten hierher."}
      body={<>
        <Show when={enters()}><Field label="Code" value={typed()} clean={(v) => v.replace(/\D/g, "").slice(0, 6)} number focus onChange={(v) => { setTyped(v); setWrong(); }} /></Show>
        <Show when={wrong()}>{(why) => <p class="note warn" role="alert">{sentence(why())}</p>}</Show>
      </>}
    ><Action label="Verbinden" glyph="IconLink" main wide disabled={busy() || (enters() && typed().length < 6)} onClick={() => void go()} /><Action label="Nicht verbinden" glyph="IconClose" wide disabled={busy()} onClick={drop} /></Start>
  );
}
/** The app, or what a return from a bank puts in front of it. */
export const Arrived = (props: { children: JSX.Element }) => (
  <Switch fallback={props.children}>
    <Match when={arrival() === "confirm" || arrival() === "enter"}><Confirm /></Match>
    <Match when={arrival() === "nothing"}><Start glyph="IconLink" title="Hier wartet keine Bank auf dich" said="Verbunden ist nichts. Entweder ist die Zeit abgelaufen, oder jemand anderes hat das Verbinden angefangen."><Action label="Zur App" glyph="IconForward" main wide onClick={drop} /></Start></Match>
  </Switch>
);
export function SignInOrCode() {
  const [here, setHere] = createSignal(false);
  return <Show when={arrival() === "show" && !here()} fallback={<SignIn />}><Code onSignIn={() => setHere(true)} /></Show>;
}

/** Asks for the password before a sensitive change, on any page and above any window. */
export function Reauth() {
  const asked = [signIn, question];
  const drop = () => { for (const api of asked) api.reauth.cancel(); };
  onMount(() => addEventListener("hashchange", drop));
  onCleanup(() => { removeEventListener("hashchange", drop); drop(); });
  return <For each={asked}>{(api) => <SignInReauthWindow api={api} text={REAUTH} />}</For>;
}

const AWAY = 60_000;
/** Keeps the app out of the page until the finger or the face was recognised, also after it was away for a while. */
export function Curtain(props: { children: JSX.Element }) {
  const [shut, setShut] = createSignal(state.lock && !mayPass());
  const drawn = createMemo(() => shut() && state.lock);
  const begun = createMemo<boolean>((was) => was || !drawn(), false);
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
    <>
      <Show when={drawn()}><Front onUnlock={() => void lift()} onPassword={() => void toSignIn()} /></Show>
      <Show when={begun()}>{props.children}</Show>
    </>
  );
}
function Front(props: { onUnlock: () => void; onPassword: () => void }) {
  onMount(() => onCleanup(cover((page) => {
    const clear = render(() => (
      <Start glyph="IconTabSecurity" title="CoinRealm ist gesperrt.">
        <Action label="Entsperren" glyph="IconCheck" main wide onClick={props.onUnlock} /><Action label="Mit Passwort anmelden" glyph="IconKey" wide onClick={props.onPassword} />
      </Start>
    ), page);
    page.querySelector("button")!.focus();
    return clear;
  })));
  return null;
}
