import type { EncryptionKey, SignInTileCard } from "@glimstone/core";
import { Card, EncryptionCard, SignInTile } from "@glimstone/solid";
import { Show, createResource, onCleanup } from "solid-js";
import { KEY, TILE } from "./access-words.ts";
import { confirmed, signIn } from "./access.ts";
import { canAsk, remember } from "./curtain.ts";
import { setOnDevice, state, sync } from "./state.ts";
import { attempt, say } from "./store.ts";
import { Switch } from "./ui.tsx";
import { ask } from "./wire.ts";

const CARDS: SignInTileCard[] = ["password", "askPassword", "twoFactor", "passkeys", "sessions"];
const NO_SERVICES = { groups: [], entries: [] };

function Encryption(props: { hueIndex: number }) {
  const [key, { refetch }] = createResource<EncryptionKey | undefined>((_, { value }) => ask<EncryptionKey>("GET", "encryption").catch(() => value));
  onCleanup(signIn.subscribe(() => void refetch()));
  const make = async () => {
    const made = await attempt(confirmed(() => ask<{ codes: string[] }>("POST", "encryption/codes")));
    if (!made) return null;
    void refetch();
    return made.codes;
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
    </div>
  );
}
