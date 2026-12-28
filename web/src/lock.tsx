import { ENCRYPTION_CARD_KEYS, createEncryptionCardFlow, type EncryptionKey, type SignInTileCard } from "@glimstone/core";
import { Button, ConnectionRow, EncryptionCard, SignInTile, Toggle, Window } from "@glimstone/solid";
import { For, Show, createEffect, createMemo, createResource, createSignal, on, onCleanup } from "solid-js";
import { KEY, OFFER, SHARING, TILE, losing } from "./access-words.ts";
import { newCodes, ownSignIn, signIn } from "./access.ts";
import { canAsk, remember } from "./curtain.ts";
import { Glyph } from "./glyph.tsx";
import { others } from "./persons.ts";
import { setOnDevice, state, sync } from "./state.ts";
import { attempt, close, say } from "./store.ts";
import { ask } from "./wire.ts";

const CARDS: SignInTileCard[] = ["password", "askPassword", "twoFactor", "passkeys", "sessions"];
const FINGER = "Mit Fingerabdruck öffnen";
/** Only the owner can take the password away, so the window says that before anybody types one. */
const INVITED: typeof TILE = { ...SHARING, password: { ...TILE.password, removeText: "Das darf nur, wer CoinRealm eingerichtet hat. Dein Passwort kannst du aber jederzeit ändern.", removeGoes: "Für dich bleibt alles beim Alten:", goes: { ...TILE.password.goes, twoFactor: "Die Zwei-Faktor-Authentifizierung bleibt an.", passkeys: { one: "{count} Passkey bleibt.", other: "{count} Passkeys bleiben." } } } };
const NO_SERVICES = { groups: [], entries: [] };

const makeCodes = () => attempt(newCodes()).then((codes) => codes ?? null);
function Encryption(props: { hueIndex: number }) {
  const [key, { refetch }] = createResource<EncryptionKey | undefined>((_, { value }) => ask<EncryptionKey>("GET", "encryption").catch(() => value));
  onCleanup(signIn.subscribe(() => void refetch()));
  // The window that follows a new password makes codes as well.
  createEffect(on(() => state.sheet, () => void refetch(), { defer: true }));
  const make = async () => {
    const codes = await makeCodes();
    if (codes) void refetch();
    return codes;
  };
  return <Show when={key.latest}>{(k) => <EncryptionCard encryption={k()} passwordSet={state.locked} onNewCodes={make} notify={say} text={KEY} app="CoinRealm" hueIndex={props.hueIndex} />}</Show>;
}

/** Offers new codes and shows them the way the card does. It stays open after a failure, since the answer may be lost and the old codes with it. */
export function CodesWindow(props: { had: boolean }) {
  const flow = createEncryptionCardFlow(() => ({ onNewCodes: makeCodes, notify: say, text: KEY, app: "CoinRealm" }));
  const [at, setAt] = createSignal(flow.state());
  onCleanup(flow.subscribe(() => setAt(flow.state())));
  const { create, copy, download, saved } = ENCRYPTION_CARD_KEYS;
  // Codes that arrive after the window is gone would be lost.
  const leave = () => { if (!at().busy) close(); };
  return (
    <Show when={at().codes} fallback={
      <Window title={KEY.codes} text={{ cancel: OFFER.later, close: OFFER.later }} onClose={leave}
        actions={[{ label: props.had ? OFFER.again : KEY.codesNew, labelKey: create, primary: true, busy: at().busy, onClick: () => { void flow.make(); return false; } }]}
      >
        <div class="glim-signin-tile-body"><p class="glim-signin-tile-text">{props.had ? OFFER.had : OFFER.none}</p></div>
      </Window>
    }>
      {(codes) => (
        <Window title={KEY.codes} text={{ cancel: KEY.saved, close: KEY.saved }} closeOnBackdrop={false} onClose={close}
          actions={[
            { label: KEY.copy, labelKey: copy, onClick: () => { void flow.copy(); return false; } },
            { label: KEY.download, labelKey: download, onClick: () => { flow.download(); return false; } },
            { label: KEY.saved, labelKey: saved, primary: true, wayOut: true },
          ]}
        >
          <div class="glim-signin-tile-body">
            <p class="glim-signin-tile-text">{KEY.codesText}</p>
            <ul class="glim-signin-tile-codes glim-signin-tile-codes--long"><For each={codes()}>{(code) => <li>{code}</li>}</For></ul>
          </div>
        </Window>
      )}
    </Show>
  );
}

export function Lock() {
  const [passkeys, { refetch }] = createResource(() => state.locked, async () => { const said = await signIn.passkeys(); return said.ok ? said.value.length : 0; });
  const text = createMemo(() => losing(!state.person.owner ? INVITED : others().length ? SHARING : TILE, passkeys.latest ?? 0));
  onCleanup(signIn.subscribe(async () => {
    void refetch();
    await sync();
    if (!state.locked && state.lock) setOnDevice({ lock: false });
  }));
  const lock = async (on: boolean) => {
    if (!on) return setOnDevice({ lock: false });
    if (!(await canAsk())) return say("Das klappt nur über https und auf einem Gerät, das dich erkennt.");
    if (await remember(state.person.name)) setOnDevice({ lock: true });
  };
  return (
    <SignInTile
      api={ownSignIn} text={text()} lang="de" providers={NO_SERVICES} cards={CARDS} notify={say} hueStart={4}
      ways={
        <ConnectionRow
          name={FINGER} mark={<Glyph name="IconFingerprint" size={32} />} status="Gilt nur auf diesem Gerät. CoinRealm fragt beim Öffnen nach deinem Finger oder deinem Gesicht. Das hält neugierige Blicke ab und jeden, der dein offenes Handy in die Hand nimmt, aber niemanden, der sich mit Browsern gut auskennt."
          control={<Toggle label={FINGER} hideLabel checked={state.lock} onChange={lock} />}
          text={{ test: "Prüfen", edit: "Bearbeiten", remove: TILE.remove }}
        />
      }
      addWays={<Button label={FINGER} labelKey={null} glyph={<Glyph name="IconFingerprint" />} disabled title={TILE.needsPassword.title} />}
      belowSignIn={<Show when={state.person.owner}><Encryption hueIndex={5} /></Show>}
    />
  );
}
