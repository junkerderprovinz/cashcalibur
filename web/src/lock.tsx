import { signInErrorText, type EncryptionKey, type SignInTileCard } from "@glimstone/core";
import { Card, EncryptionCard, SignInReauthWindow, SignInTile } from "@glimstone/solid";
import { For, Show, createResource, onCleanup } from "solid-js";
import { KEY, REAUTH, REFUSED, TILE } from "./access-words.ts";
import { keyCodes, signIn } from "./access.ts";
import { canAsk, remember } from "./curtain.ts";
import { setOnDevice, state, sync } from "./state.ts";
import { say } from "./store.ts";
import { Switch } from "./ui.tsx";
import { ask } from "./wire.ts";

const CARDS: SignInTileCard[] = ["password", "askPassword", "twoFactor", "passkeys", "sessions"];
const NO_SERVICES = { groups: [], entries: [] };

function Encryption(props: { hueIndex: number }) {
  const [key, { refetch }] = createResource<EncryptionKey | undefined>((_, { value }) => ask<EncryptionKey>("GET", "encryption").catch(() => value));
  for (const api of [signIn, keyCodes]) onCleanup(api.subscribe(() => void refetch()));
  const make = async () => {
    const made = await keyCodes.newRecoveryCodes();
    if (made.ok) return made.value.codes;
    // Whoever closed the question for the password knows why there are no codes.
    if (!made.askPassword) say(signInErrorText(REFUSED, made));
    return null;
  };
  return <Show when={key.latest}>{(k) => <EncryptionCard encryption={k()} passwordSet={state.locked} onNewCodes={make} notify={say} text={KEY} app="CoinTriumph" hueIndex={props.hueIndex} />}</Show>;
}

export function Lock() {
  onCleanup(signIn.subscribe(async () => {
    await sync();
    if (!state.locked && state.lock) setOnDevice({ lock: false });
  }));
  const lock = async (on: boolean) => {
    if (!on) return setOnDevice({ lock: false });
    if (!state.locked) return say("Setz dafür zuerst ein Passwort.");
    if (!(await canAsk())) return say("Das klappt nur über https und auf einem Gerät, das dich erkennt.");
    if (await remember(state.person.name)) setOnDevice({ lock: true });
  };
  return (
    <div class="stack gap">
      <Card title="Sperre" hueIndex={4}>
        <div class="rows">
          <Switch label="Mit Fingerabdruck öffnen" art="c-passwort" checked={state.lock} onChange={lock} />
          <Switch label="Beträge verbergen" art="h-theatermaske" checked={state.hide} onChange={(hide) => setOnDevice({ hide })} />
        </div>
      </Card>
      <SignInTile api={signIn} text={TILE} lang="de" providers={NO_SERVICES} cards={CARDS} notify={say} hueStart={5} belowSignIn={<Show when={state.person.owner}><Encryption hueIndex={6} /></Show>} />
      <For each={[signIn, keyCodes]}>{(api) => <SignInReauthWindow api={api} text={REAUTH} />}</For>
    </div>
  );
}
