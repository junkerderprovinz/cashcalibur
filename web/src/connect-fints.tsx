import { For, Show, createEffect, createSignal, on, onCleanup } from "solid-js";
import { BANK_LIMITS, fileOnly } from "./bank-list.ts";
import { BankTile } from "./bank-tile.tsx";
import { useBusy } from "./busy.ts";
import { Field } from "./fields.tsx";
import { flickerCode } from "./flicker.ts";
import { Flicker } from "./flicker.tsx";
import { t } from "./i18n.ts";
import { sentence } from "./refusals.ts";
import { useSignIn, type Question } from "./sign-in.ts";
import { send, state } from "./state.ts";
import { attempt, say } from "./store.ts";
import { SearchField } from "./tiles.tsx";
import { Action, Row, Tile, Typing, steps, type FrameParts } from "./ui.tsx";
import { HandHint, forwardFoot, lookedFor, ownersPart, walk, type Way } from "./way.tsx";
import { ask } from "./wire.ts";

interface Found { code: string; name: string; city: string; address: boolean }
interface About { product: boolean; banks: Found[] }
const search = (find: string) => ask<About>("GET", `fints?find=${encodeURIComponent(find)}`);
const TYPING = 250;

/** Speaks to the bank itself. Every app needs a registration number for that. */
export function byFints(way: Way, byStatement: (bank: string) => void) {
  const again = way.bank;
  const trouble = state.banks.find((b) => b.name === again)?.trouble ?? "";
  /** Without its access a bank has to be picked again. */
  const lost = !again || trouble === "access_missing";
  const [at, setAt] = createSignal<"wait" | "setup" | "banks" | "again" | Found>(lost ? "wait" : trouble.startsWith("product_") ? "setup" : "again");
  const enrol = () => setAt("setup");
  const arrive = async () => {
    const about = await attempt(search(""));
    if (about) setAt(about.product ? "banks" : "setup");
    else way.back();
  };
  if (lost) void arrive();

  const setUp = (): FrameParts => {
    const [number, setNumber] = createSignal("");
    const { busy, run } = useBusy();
    const go = () => run(async () => { if (await attempt(send("fints", { product: number().trim() }, "PUT").then(() => true))) setAt(lost ? "banks" : "again"); });
    return {
      title: t("Set up FinTS"), back: way.back,
      body: <div class="stack"><p class="said">{t("With FinTS the app gets your transactions straight from the bank. You only need to get a registration number once, and it then works for every bank. It's free on fints.org.")}</p><Field label={t("Registration number")} glyph="IconKey" value={number()} onChange={setNumber} /></div>,
      foot: forwardFoot(way.back, t("Continue"), "IconForward", () => void go(), () => busy() || !number().trim()),
    };
  };
  const list = (): FrameParts => {
    const [find, setFind] = createSignal(lookedFor(way));
    const [banks, setBanks] = createSignal<Found[]>([]);
    const [searched, setSearched] = createSignal("");
    createEffect(on(find, (text) => {
      const late = setTimeout(async () => {
        const about = text.trim() ? await attempt(search(text)) : { banks: [] };
        if (!about || find() !== text) return;
        setBanks(about.banks);
        setSearched(text.trim());
      }, TYPING);
      onCleanup(() => clearTimeout(late));
    }));
    const files = () => (find().trim() ? fileOnly(find()) : []);
    return {
      title: t("Which bank?"), back: way.back,
      body: (
        <div class="stack">
          <SearchField label={t("Search for a bank")} hint={t("Name of your bank")} value={find()} onChange={setFind} />
          <div class="rows banklist">
            <For each={banks()}>{(b) => <Row name={b.name} sub={b.name !== again && state.banks.some((x) => x.name === b.name) ? t("already connected") : b.city} tile={<BankTile bank={b.name} />} onClick={() => setAt(b)} />}</For>
            <For each={files()}>{(name) => <Row name={name} sub={BANK_LIMITS[name].short} tile={<BankTile bank={name} />} onClick={() => byStatement(name)} />}</For>
            <Show when={!find().trim()}><p class="nothing">{t("Type the name, the town or the bank code.")}</p></Show>
            <Show when={searched() && !banks().length && !files().length}><p class="nothing">{t("I can't find this bank. Try a part of its name.")}</p></Show>
          </div>
        </div>
      ),
    };
  };
  return walk(at, (now) => {
    if (now === "again") return signIn(again!, way.back, way.done, enrol);
    if (typeof now === "object") return signIn(now.name, () => setAt("banks"), way.done, enrol, now);
    const parts = now === "setup" ? (state.person.owner ? setUp() : ownersPart("FinTS", way.back, t("The registration number for FinTS is still missing here. It's best to ask whoever set up CashCalibur. After that you can connect your bank."))) : now === "banks" ? list() : { title: "FinTS", back: way.back, body: <Typing /> };
    return () => parts;
  });
}

/** Until a new PIN is typed the server does not use the old one again. */
const NEW_PIN = ["pin_wrong", "access_locked"];
/** A bank that is here already still knows its login, and mostly its PIN too. */
function signIn(name: string, leave: () => void, done: (name: string) => void, enrol: () => void, bank?: Found) {
  const [login, setLogin] = createSignal("");
  const [pin, setPin] = createSignal("");
  const [address, setAddress] = createSignal("");
  const { busy, run } = useBusy();
  const { question, start, answer, stop } = useSignIn(done, (code) => {
    if (code === "pin_wrong") setPin("");
    if (code.startsWith("product_")) enrol();
    say(sentence(code));
  });
  const asksAddress = () => bank?.address === false;
  const knowsPin = () => !bank && !NEW_PIN.includes(state.banks.find((b) => b.name === name)?.trouble ?? "");
  const ready = () => (!!pin() || knowsPin()) && (!bank || !!login().trim()) && (!asksAddress() || !!address().trim());
  const typedAddress = () => (asksAddress() ? { address: address().trim() } : {});
  const go = () => run(() => start(bank ? { name, fields: { bank: bank.code, login: login().trim(), pin: pin(), ...typedAddress() } } : { again: name, fields: pin() ? { pin: pin() } : {} }));
  return steps(question, (q) => {
    if (q) return askedBy(name, q, stop, answer);
    return {
      title: name, back: leave,
      body: (
        <div class="stack">
          <p class="said">{t("Use the same details as for online banking. They stay encrypted on your server.")}</p>
          <Show when={bank}><Field label={t("Login name")} glyph="IconAccounts" value={login()} onChange={setLogin} /></Show>
          <Field label="PIN" hint={knowsPin() ? t("PIN, if it is new") : undefined} glyph="IconKey" secret value={pin()} onChange={setPin} />
          <Show when={asksAddress()}><Field label={t("FinTS address")} glyph="IconServer" hint={t("FinTS address of the bank, such as https://…")} value={address()} onChange={setAddress} /></Show>
          <Show when={bank}><HandHint /></Show>
        </div>
      ),
      foot: forwardFoot(leave, t("Sign in"), "IconSignIn", () => void go(), () => busy() || !ready()),
    };
  });
}

function askedBy(name: string, q: Question, stop: () => void, answer: (text: string) => void): FrameParts {
  const back = <Action label={t("Back")} glyph="IconBack" onClick={stop} />;
  const at = String(q.nr);
  if (q.step === "method") return { title: t("How do you approve?"), at, back: stop, foot: back, body: <div class="rows"><For each={q.methods}>{(m) => <Row name={m.name} plain onClick={() => answer(m.id)} />}</For></div> };
  if (q.step === "device" && q.devices.length) return { title: t("On which device?"), at, back: stop, foot: back, body: <div class="rows"><For each={q.devices}>{(d) => <Row name={d} plain tile={<Tile art="c-smartphone" />} onClick={() => answer(d)} />}</For></div> };
  if (q.step === "device" || q.step === "tan") {
    const [typed, setTyped] = createSignal("");
    const tan = q.step === "tan" ? q : undefined;
    return {
      title: tan ? name : t("On which device?"), at, back: stop,
      body: (
        <div class="stack">
          <Show when={tan} fallback={<p class="said">{t("The bank doesn't say which devices you have. What is yours called there?")}</p>}>
            {(asked) => (
              <>
                <Show when={asked().wrong}><p class="note warn" role="alert">{t("The bank didn't accept this TAN.")}</p></Show>
                <p class="said" style={{ "white-space": "pre-line" }}>{asked().text || t("The bank wants a TAN from you.")}</p>
                <Show when={asked().picture}>{(src) => <img src={src()} alt={t("Picture for your TAN generator")} style={{ "max-width": "100%", "justify-self": "center", background: "white" }} />}</Show>
                <Show when={flickerCode(asked().flicker ?? "")}>{(code) => <Flicker code={code()} />}</Show>
              </>
            )}
          </Show>
          <Field label={tan ? "TAN" : t("Name of the device")} glyph={tan ? "IconKey" : undefined} value={typed()} onChange={setTyped} focus />
        </div>
      ),
      foot: forwardFoot(stop, t("Continue"), "IconForward", () => answer(typed().trim()), () => !typed().trim()),
    };
  }
  const confirm = q.step === "confirm" ? q : undefined;
  return {
    title: name, at, back: stop,
    body: (
      <Show when={confirm} fallback={<div class="blank small"><Tile glyph="IconSync" /><h2>{t("Asking the bank")}</h2></div>}>
        {(c) => <div class="blank small"><Tile art="c-smartphone" /><h2>{t("Approve the sign-in in your banking app")}</h2><Show when={c().text}><p class="from">{c().text}</p></Show></div>}
      </Show>
    ),
    foot: confirm?.button ? forwardFoot(stop, t("I've approved it"), "IconCheck", () => answer("ok")) : back,
  };
}
