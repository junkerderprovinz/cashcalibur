import { shake, signInCardHandlers, signInCodeShape, signInReauthError, type SignInAnswer, type SignInApi, type SignInRemoved } from "@glimstone/core";
import { Button, FieldRow, PasswordField, SignInCard, SignInReauthWindow, TextField, Window } from "@glimstone/solid";
import { For, Match, Show, Switch, createEffect, createMemo, createResource, createSignal, on, onCleanup, onMount, untrack, type JSX } from "solid-js";
import { render } from "solid-js/web";
import { CARD, REAUTH, REFUSED, SHORT, USED_LINK, WITH_CODE, afterReset } from "./access-words.ts";
import { accept, asksCode, invitee, offerCodes, question, signIn, typeCode, typedCode, unlock } from "./access.ts";
import { useBusy } from "./busy.ts";
import { arrival, code, confirmBank, drop } from "./came-back.ts";
import { byPassword, cover, mayPass, recognise, signedIn } from "./curtain.ts";
import { Field } from "./fields.tsx";
import { Glyph } from "./glyph.tsx";
import { t } from "./i18n.ts";
import { Logo, signInMark } from "./logo.tsx";
import { look } from "./look.ts";
import { sentence } from "./refusals.ts";
import { AGAIN, enter, setOnDevice, signOut, state, sync } from "./state.ts";
import { say } from "./store.ts";
import { Action, Typing, go } from "./ui.tsx";

/** Set while somebody is here because of an invitation that counts no more. */
const [usedLink, setUsedLink] = createSignal(false);

const comeIn = () => { signedIn(); return enter(); };
function SignIn() {
  const [offer] = createResource(async () => { const said = await signIn.options(); return said.ok ? said.value : undefined; });
  const [removed, setRemoved] = createSignal<SignInRemoved>();
  const card = signInCardHandlers(signIn, { words: REFUSED, onSignedIn: () => undefined, onReset: setRemoved });
  const inside = async (said: SignInAnswer) => { if (said.ok) await comeIn(); return said; };
  onCleanup(() => setUsedLink(false));
  return (
    <SignInCard
      class="gate" logo={<Logo size={96} />} mark={signInMark(look().accent)} scene={look().signIn} appName="CashCalibur" text={CARD} note={usedLink() ? USED_LINK : undefined} autoFocus reset minPassword={offer()?.minPassword}
      onSignIn={(typed) => card.onSignIn(typed).then(inside)} onPasskeyOffer={offer()?.passkeys ? (signal) => card.onPasskeyOffer(signal).then(inside) : undefined}
      onAskCode={card.onAskCode} onSetPassword={card.onSetPassword}
      step={<Show when={removed()}>{(gone) => <ResetDone removed={gone()} />}</Show>}
    />
  );
}
/** Whoever signs in with a passkey next has to know that it is gone. */
const ResetDone = (props: { removed: SignInRemoved }) => (
  <div class="glim-signin-form">
    <p class="glim-signin-note" role="status"><b>{t("Your new password is set.")}</b> {afterReset(props.removed)}</p>
    <Button label={t("Continue")} labelKey="next" tone="accent" onClick={() => void comeIn().then(offerCodes)} />
  </div>
);
/** A server on another machine lacks what kept its key, so it needs the password once before it can show the sign-in. */
export function Moved() {
  const again = setInterval(() => void sync(), AGAIN);
  onCleanup(() => clearInterval(again));
  return (
    <SignInCard
      class="gate" logo={<Logo size={96} />} mark={signInMark(look().accent)} scene={look().signIn} appName="CashCalibur" autoFocus note={t("CashCalibur is running on another server now and can't open the data there yet. Enter the password of the person who set up CashCalibur, or one of their recovery codes. Once is enough.")}
      text={{ ...CARD, password: t("Password or recovery code"), signIn: t("Open the data"), signingIn: t("Opening") }} labelKeys={{ signIn: "unlock" }} onSignIn={({ password }) => unlock(password)}
    />
  );
}
/** Where the link of an invitation leads. The password chosen here belongs to the invited person alone. */
export function Invitation(props: { code: string }) {
  const [name] = createResource(() => props.code, invitee);
  const note = () => (name() ? t("Hello {name}, choose a password. You'll sign in with it from now on.", { name: name()! }) : t("Choose a password. You'll sign in with it from now on."));
  return (
    <SignInCard
      class="gate" logo={<Logo size={96} />} mark={signInMark(look().accent)} scene={look().signIn} appName="CashCalibur" autoFocus newPassword note={note()} text={{ ...CARD, signIn: t("Accept the invitation") }}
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
const Again = () => <Action label={t("Try again")} glyph="IconRefresh" main wide onClick={retry} />;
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
  return <Start glyph="IconCloud" title={t("The server isn't answering.")} said={t("Is it running, and are you on its network?")}><Again /></Start>;
}

export function Renewing() {
  const again = setInterval(() => void sync(), AGAIN);
  onCleanup(() => clearInterval(again));
  return <Start glyph="IconTabSecurity" title={t("CashCalibur is being encrypted again.")} said={t("This usually takes only a few minutes. After that it carries on here by itself.")}>{null}</Start>;
}

/** Without a password the server only answers under addresses that nobody outside can point at it. */
export const Stranger = () => (
  <Start
    glyph="IconTabSecurity" title={t("There's no password here yet.")}
    said={t("Open CashCalibur once at its address in your home network, for example the IP of the server, and set a password under Settings > Lock. After that it also works at {host}.", { host: location.hostname })}
  ><Again /></Start>
);

/** What a browser shows that came back from a bank and in which nobody is signed in. Only whoever has the app that sent them there can use the code. */
const Code = (props: { onSignIn: () => void }) => (
  <Start glyph="IconLink" title={t("Now go back to the app")} said={t("Enter this code there and your bank is connected.")} body={
    <>
      <p class="big glim-num">{code()!.replace(/^(\d{3})/, "$1 ")}</p>
      <p class="note warn">{t("Did someone send you a link to your bank? Then close this page and don't give the code to anyone. Without it nothing gets connected.")}</p>
    </>
  }><Action label={t("Sign in here in the browser")} glyph="IconKey" wide onClick={props.onSignIn} /></Start>
);
/** The bank that waits, which the server forgets as soon as it connects it. */
const bankHere = () => untrack(() => state.consent) || t("your bank");
const Connecting = () => <Start glyph="IconLink" title={t("Connecting {bank}", { bank: bankHere() })} said={t("Just a moment, your accounts are on their way.")} body={<Typing />}>{null}</Start>;
/** Stands in front of the app until somebody back from their bank has said whether to connect it. */
function Confirm() {
  const [typed, setTyped] = createSignal("");
  const [wrong, setWrong] = createSignal<string>();
  const { busy, run } = useBusy();
  const enters = () => arrival() === "enter";
  const bank = bankHere();
  const go = () => run(async () => { setWrong(await confirmBank(code() ?? typed())); });
  return (
    <Start
      glyph="IconLink" title={t("Connect {bank}?", { bank })}
      said={enters() ? t("A page opened after you agreed at your bank. Enter the code from that page here. If there's none, tap Connect over there.") : t("Everything worked at your bank. Tap Connect to bring your accounts here.")}
      body={<>
        <Show when={enters()}><Field label={t("Code")} value={typed()} clean={(v) => v.replace(/\D/g, "").slice(0, 6)} number focus onChange={(v) => { setTyped(v); setWrong(); }} /></Show>
        <Show when={wrong()}>{(why) => <p class="note warn" role="alert">{sentence(why())}</p>}</Show>
      </>}
    ><Action label={t("Connect")} glyph="IconLink" main wide disabled={busy() || (enters() && typed().length < 6)} onClick={() => void go()} /><Action label={t("Don't connect")} glyph="IconClose" wide disabled={busy()} onClick={drop} /></Start>
  );
}
/** The app, or what a return from a bank puts in front of it. */
export const Arrived = (props: { children: JSX.Element }) => (
  <Switch fallback={props.children}>
    <Match when={arrival() === "confirm" || arrival() === "enter"}><Confirm /></Match>
    <Match when={arrival() === "connecting"}><Connecting /></Match>
    <Match when={arrival() === "nothing"}><Start glyph="IconLink" title={t("No bank is waiting for you here")} said={t("Nothing is connected. Either the time ran out or someone else started connecting.")}><Action label={t("Go to the app")} glyph="IconForward" main wide onClick={drop} /></Start></Match>
  </Switch>
);
/** What is left of the bank's window where the browser doesn't let it close itself. */
export const HandedOver = () => <Start glyph="IconCheck" title={t("All done here")} said={t("You can close this window. CashCalibur carries on in the other one.")}>{null}</Start>;
export function SignInOrCode() {
  const [here, setHere] = createSignal(false);
  return <Show when={arrival() === "show" && !here()} fallback={<SignIn />}><Code onSignIn={() => setHere(true)} /></Show>;
}

/** The library's question with a field for the code, which it does not have. */
function CodeQuestion(props: { api: SignInApi }) {
  const { reauth } = props.api;
  const [at, setAt] = createSignal(reauth.state());
  onCleanup(reauth.subscribe(() => setAt(reauth.state())));
  let refused: () => void = () => {};
  const refusals = createMemo(() => at().refused);
  createEffect(on(refusals, () => {
    refused();
    // The question may be cancelled while the answer is on its way.
    const button = document.querySelector<HTMLElement>("[data-signin-reauth=confirm]");
    if (button) refused = shake(button);
  }, { defer: true }));
  onCleanup(() => refused());
  const ready = () => at().password !== "" && !!signInCodeShape(typedCode());
  const go = () => { if (ready()) void reauth.submit(); };
  const byEnter = (e: KeyboardEvent) => { if (e.key === "Enter") { e.preventDefault(); go(); } };
  const codeError = () => (at().error === "wrongCode" ? WITH_CODE.wrong : at().error === "throttledLong" as string ? WITH_CODE.throttled : undefined);
  return (
    <Show when={at().asking}>
      <Window title={REAUTH.title} text={REAUTH} closeOnBackdrop={false} onClose={reauth.cancel}
        actions={[{ label: REAUTH.confirm, labelKey: "confirm", primary: true, busy: at().busy, disabled: !ready(), attrs: { "data-signin-reauth": "confirm" }, onClick: () => { go(); return false; } }]}
      >
        <div class="glim-signin-tile-body">
          <p class="glim-signin-tile-text">{WITH_CODE.text}</p>
          <FieldRow label={REAUTH.password}>
            <PasswordField autocomplete="current-password" value={at().password} onInput={(e) => reauth.set(e.currentTarget.value)} onKeyDown={byEnter} text={REAUTH} error={codeError() ? undefined : signInReauthError(REAUTH, at().error)} />
          </FieldRow>
          <FieldRow label={WITH_CODE.code}>
            <TextField autocomplete="one-time-code" spellcheck={false} width="medium" value={typedCode()} onInput={(e) => { typeCode(e.currentTarget.value); reauth.set(at().password); }} onKeyDown={byEnter} error={codeError()} />
          </FieldRow>
        </div>
      </Window>
    </Show>
  );
}
/** Asks for the password before a sensitive change, on any page and above any window. */
export function Reauth() {
  const asked = [signIn, question];
  const drop = () => { for (const api of asked) api.reauth.cancel(); };
  onMount(() => addEventListener("hashchange", drop));
  onCleanup(() => { removeEventListener("hashchange", drop); drop(); });
  return <For each={asked}>{(api) => <Show when={asksCode()} fallback={<SignInReauthWindow api={api} text={REAUTH} />}><CodeQuestion api={api} /></Show>}</For>;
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
      <Start glyph="IconTabSecurity" title={t("CashCalibur is locked.")}>
        <Action label={t("Unlock")} glyph="IconCheck" main wide onClick={props.onUnlock} /><Action label={t("Sign in with your password")} glyph="IconKey" wide onClick={props.onPassword} />
      </Start>
    ), page);
    page.querySelector("button")!.focus();
    return clear;
  })));
  return null;
}
