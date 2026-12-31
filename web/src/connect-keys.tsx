import { For, Show, createMemo, createSignal } from "solid-js";
import { useBusy } from "./busy.ts";
import { EXCHANGES, chainOf, exchangeMark, isSecret, type Exchange } from "./coins.tsx";
import { Field } from "./fields.tsx";
import { t } from "./i18n.ts";
import { state } from "./state.ts";
import { SearchField, Tiles } from "./tiles.tsx";
import { steps, type FrameParts } from "./ui.tsx";
import { connectBank, forwardFoot, type Way } from "./way.tsx";
import type { Route } from "./ways.ts";

/** What the server calls the fields of a route, in the order they are asked for. */
const FIELDS: Record<string, string[]> = { simplefin: ["token"], lunchflow: ["key"], snaptrade: ["client", "key"], akahu: ["app", "user"], pluggy: ["client", "secret", "item"], up: ["token"], monobank: ["token"] };

export function byRoute(route: Route, way: Way): () => FrameParts {
  const [typed, setTyped] = createSignal(route.fields.map(() => ""));
  const { busy, run } = useBusy();
  const go = () => run(async () => {
    const name = await connectBank(route.id, route.name, Object.fromEntries(FIELDS[route.id].map((key, i) => [key, typed()[i].trim()])), way.bank);
    if (name) way.done(name);
  });
  const parts = {
    title: t("Connect {name}", { name: route.name }), back: way.back,
    body: (
      <div class="stack">
        <p class="said">{route.said}</p>
        <For each={route.fields}>{(label, i) => <Field label={label} glyph="IconKey" secret={/token|key|secret/i.test(label)} value={typed()[i()]} onChange={(v) => setTyped(typed().with(i(), v))} />}</For>
        <Show when={route.from}><p class="from">{route.from}</p></Show>
      </div>
    ),
    foot: forwardFoot(way.back, t("Connect"), "IconLink", () => void go(), () => busy() || typed().some((v) => !v.trim())),
  };
  return () => parts;
}

const NAMES: Record<string, string> = { BTC: "Bitcoin", ETH: "Ethereum", SOL: "Solana", LTC: "Litecoin" };
export function byAddress(way: Way): () => FrameParts {
  const [address, setAddress] = createSignal("");
  const [name, setName] = createSignal("");
  const { busy, run } = useBusy();
  const chain = () => chainOf(address());
  const secret = () => isSecret(address());
  const many = () => /^[xyz]pub/.test(address().trim());
  const go = () => run(async () => {
    const called = name().trim() || "Wallet";
    if (await connectBank("address", chain()!.bank, { address: address().trim(), name: called })) way.done(called);
  });
  const kind = createMemo(() => (secret() ? "secret" : (chain()?.sign ?? (address().trim() ? "other" : ""))));
  const told = () => {
    if (kind() === "secret") return <p class="note warn" role="alert">{t("This looks like your secret key or your recovery words. Don't enter them anywhere, not even here.")}</p>;
    if (kind() in NAMES) return <p class="note ok" role="status">{many() ? t("{coin} recognised. With the xpub the app finds every address of this wallet.", { coin: NAMES[kind()] }) : t("{coin} recognised.", { coin: NAMES[kind()] })}</p>;
    return kind() && <p class="note">{t("I don't recognise this address yet. Bitcoin, Ethereum, Solana and Litecoin work.")}</p>;
  };
  const parts = {
    title: t("Connect a wallet"), back: way.back,
    body: (
      <div class="stack">
        <p class="said">{t("The public address is enough. It lets the app see the balance, but not spend anything.")}</p>
        <Field label={t("Address or xpub")} glyph="IconLink" hint={t("Address or xpub, such as bc1…")} value={address()} onChange={setAddress} />
        {told()}
        <Field label={t("Name")} hint={t("Name, such as Hardware wallet")} value={name()} onChange={setName} />
      </div>
    ),
    foot: forwardFoot(way.back, t("Connect"), "IconLink", () => void go(), () => busy() || !chain() || secret()),
  };
  return () => parts;
}

export function byExchange(way: Way, first?: Exchange) {
  const [exchange, setExchange] = createSignal(first);
  const [find, setFind] = createSignal("");
  const hits = () => EXCHANGES.filter((e) => e.name.toLowerCase().includes(find().trim().toLowerCase()));
  const pick = (id: string) => { setFind(""); setExchange(EXCHANGES.find((e) => e.id === id)); };
  return steps(exchange, (x) => {
    if (x) return withKey(x, way, first ? way.back : () => setExchange());
    return {
      title: t("Which exchange?"), back: way.back,
      body: (
        <div class="stack exchanges">
          <SearchField label={t("Search for an exchange")} hint={t("Name of your exchange")} value={find()} onChange={setFind} />
          <Tiles groups={[""]} items={hits().map((e) => ({ id: e.id, name: e.name, group: "", mark: exchangeMark(e.name)! }))} onPick={pick} />
          <Show when={!hits().length}><p class="nothing">{t("I can't find this exchange. You can add your coins with the wallet address or by hand.")}</p></Show>
        </div>
      ),
    };
  });
}
function withKey(x: Exchange, way: Way, back: () => void): FrameParts {
  const [key, setKey] = createSignal("");
  const [secret, setSecret] = createSignal("");
  const [phrase, setPhrase] = createSignal("");
  const { busy, run } = useBusy();
  const said = () => {
    const values = { exchange: x.name, rights: x.rights ?? t("reading") };
    return state.banks.some((b) => b.via === x.id && b.name !== way.bank)
      ? t("{exchange} is already connected. For another account, create an API key there and allow it only {rights}. The app can then read, but not trade or withdraw anything.", values)
      : t("Create an API key at {exchange} and allow it only {rights}. The app can then read, but not trade or withdraw anything.", values);
  };
  const ready = () => !!key().trim() && (x.secret === false || !!secret().trim()) && (!x.phrase || !!phrase().trim());
  const go = () => run(async () => {
    // A field of one line runs the frame of a PEM key together with what is inside it.
    const bare = secret().replace(/-----[^-]+-----/g, "").trim();
    const name = await connectBank(x.id, x.name, { key: key().trim(), secret: bare, passphrase: phrase().trim(), name: "Börsenkonto" }, way.bank);
    if (name) way.done(name);
  });
  return {
    title: x.name, back,
    body: (
      <div class="stack">
        <p class="said">{said()}</p>
        <Field label={t("API key")} glyph="IconKey" value={key()} onChange={setKey} />
        <Show when={x.secret !== false}><Field label={t("API secret")} glyph="IconKey" secret value={secret()} onChange={setSecret} /></Show>
        <Show when={x.phrase}><Field label={t("Passphrase")} glyph="IconKey" secret value={phrase()} onChange={setPhrase} /></Show>
        <Show when={x.hint}><p class="from">{x.hint}</p></Show>
      </div>
    ),
    foot: forwardFoot(back, t("Connect"), "IconLink", () => void go(), () => busy() || !ready()),
  };
}
