import { ENCRYPTION_CARD_KEYS, createEncryptionCardFlow, type EncryptionKey, type SignInTileCard } from "@glimstone/core";
import { Button, ConnectionRow, EncryptionCard, InfoBubble, SignInTile, Toggle, Window } from "@glimstone/solid";
import { For, Show, createEffect, createMemo, createResource, createSignal, on, onCleanup, onMount } from "solid-js";
import { INVITED, KEY, OFFER, RENEW, SHARING, TILE, losing } from "./access-words.ts";
import { forgetPasswords, newCodes, ownSignIn, renewKey, signIn } from "./access.ts";
import { useBusy } from "./busy.ts";
import { canAsk, remember } from "./curtain.ts";
import { Glyph } from "./glyph.tsx";
import { language, t } from "./i18n.ts";
import { others } from "./persons.ts";
import { setOnDevice, state, sync } from "./state.ts";
import { attempt, close, say } from "./store.ts";
import { ask } from "./wire.ts";

const CARDS: SignInTileCard[] = ["password", "askPassword", "twoFactor", "passkeys", "sessions"];
const FINGER = t("Open with your fingerprint");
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
  return <Show when={key.latest}>{(k) => <EncryptionCard oneSetOfCodes encryption={k()} passwordSet={state.locked} onNewCodes={make} notify={say} text={KEY} app="CashCalibur" hueIndex={props.hueIndex} />}</Show>;
}

/** Offers new codes and shows them the way the card does. After a new password it offers a new key as well, and after that one it makes the codes by itself. It stays open after a failure, since the answer may be lost and the old codes with it. */
export function CodesWindow(props: { had: boolean; renewable?: boolean; renewed?: boolean }) {
  const flow = createEncryptionCardFlow(() => ({ onNewCodes: makeCodes, notify: say, text: KEY, app: "CashCalibur" }));
  const [at, setAt] = createSignal(flow.state());
  onCleanup(flow.subscribe(() => setAt(flow.state())));
  onCleanup(forgetPasswords);
  onMount(() => { if (props.renewed) void flow.make(); });
  const [known, setKnown] = createSignal(false);
  const { busy, run } = useBusy();
  const renew = () => run(async () => { if (await attempt(renewKey()) === false) say(RENEW.failed); });
  const { create, copy, download, saved } = ENCRYPTION_CARD_KEYS;
  // Codes that arrive after the window is gone would be lost.
  const leave = () => { if (!at().busy && !busy()) close(); };
  return (
    <Show when={at().codes} fallback={
      <Window title={KEY.codes} text={{ cancel: OFFER.later, close: OFFER.later }} onClose={leave}
        actions={[known() ? { label: RENEW.start, labelKey: null, glyph: <Glyph name="IconKey" />, primary: true, busy: busy(), onClick: () => { void renew(); return false; } } : { label: props.had ? OFFER.again : KEY.codesNew, labelKey: create, primary: true, busy: at().busy, onClick: () => { void flow.make(); return false; } }]}
      >
        <div class="glim-signin-tile-body">
          <p class="glim-signin-tile-text">{known() ? RENEW.text : props.renewed ? RENEW.done : props.had ? OFFER.had : OFFER.none}</p>
          <Show when={props.renewable}><Toggle label={RENEW.known} checked={known()} disabled={busy()} onChange={setKnown} /></Show>
        </div>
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
            <p class="glim-signin-tile-text">{KEY.codesTextAll}</p>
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
    if (!(await canAsk())) return say(t("This only works over https and on a device that recognises you."));
    if (await remember(state.person.name)) setOnDevice({ lock: true });
  };
  return (
    <SignInTile
      api={ownSignIn} text={text()} lang={language} providers={NO_SERVICES} cards={CARDS} notify={say} hueStart={4} oneSetOfCodes={state.person.owner}
      ways={
        <ConnectionRow
          class="finger" name={FINGER} mark={<Glyph name="IconFingerprint" size={32} />} badges={<InfoBubble tip={t("On this device CashCalibur asks for your finger or your face when you open it. That keeps curious eyes away but is no replacement for a password.")} />}
          control={<Toggle label={FINGER} hideLabel checked={state.lock} onChange={lock} />}
          text={{ test: t("Check"), edit: t("Edit"), remove: TILE.remove }}
        />
      }
      addWays={<Button label={FINGER} labelKey={null} glyph={<Glyph name="IconFingerprint" />} disabled title={TILE.needsPassword.title} />}
      belowSignIn={<Show when={state.person.owner}><Encryption hueIndex={5} /></Show>}
    />
  );
}
