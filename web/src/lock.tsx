import type { EncryptionKey, SignInTileCard } from "@glimstone/core";
import { ConnectionRow, EncryptionCard, FieldRow, SignInTile, Toggle } from "@glimstone/solid";
import { Show, createResource, onCleanup } from "solid-js";
import { KEY, TILE } from "./access-words.ts";
import { confirmed, signIn } from "./access.ts";
import { canAsk, remember } from "./curtain.ts";
import { Glyph } from "./glyph.tsx";
import { setOnDevice, state, sync } from "./state.ts";
import { attempt, say } from "./store.ts";
import { ask } from "./wire.ts";

const CARDS: SignInTileCard[] = ["password", "askPassword", "twoFactor", "passkeys", "sessions"];
const FINGER = "Mit Fingerabdruck öffnen";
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
  return <Show when={key.latest}>{(k) => <EncryptionCard encryption={k()} passwordSet={state.locked} onNewCodes={make} notify={say} text={KEY} app="CoinRealm" hueIndex={props.hueIndex} />}</Show>;
}

export function Lock() {
  onCleanup(signIn.subscribe(async () => {
    await sync();
    if (!state.locked && state.lock) setOnDevice({ lock: false });
  }));
  const lock = async (on: boolean) => {
    if (!on) return setOnDevice({ lock: false });
    if (!(await canAsk())) return say("Das klappt nur über https und auf einem Gerät, das dich erkennt.");
    if (await remember(state.person.name)) setOnDevice({ lock: true });
  };
  const waiting = () => (state.locked ? undefined : TILE.needsPassword.title);
  return (
    <SignInTile
      api={signIn} text={TILE} lang="de" providers={NO_SERVICES} cards={CARDS} notify={say} hueStart={4}
      ways={
        <ConnectionRow
          name={FINGER} mark={<Glyph name="IconPhone" size={32} />} status="Gilt nur auf diesem Gerät. CoinRealm fragt beim Öffnen nach deinem Finger oder deinem Gesicht."
          control={<Toggle label={FINGER} hideLabel checked={state.lock} refused={waiting()} onChange={lock} />}
          text={{ test: "Prüfen", edit: "Bearbeiten", remove: TILE.remove }}
        />
      }
      belowSignIn={<Show when={state.person.owner}><Encryption hueIndex={5} /></Show>}
    >
      <FieldRow label="Beträge verbergen"><Toggle checked={state.hide} onChange={(hide) => setOnDevice({ hide })} /></FieldRow>
    </SignInTile>
  );
}
