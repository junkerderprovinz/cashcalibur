import { For, Show, createMemo, createSignal } from "solid-js";
import { useBusy } from "./busy.ts";
import { EXCHANGES, chainOf, exchangeMark, isSecret, type Exchange } from "./coins.tsx";
import { Field } from "./fields.tsx";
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
    title: `${route.name} verbinden`, back: way.back,
    body: (
      <div class="stack">
        <p class="said">{route.said}</p>
        <For each={route.fields}>{(label, i) => <Field label={label} glyph="IconKey" secret={/Token|Key|Secret/.test(label)} value={typed()[i()]} onChange={(v) => setTyped(typed().with(i(), v))} />}</For>
        <Show when={route.from}><p class="from">{route.from}</p></Show>
      </div>
    ),
    foot: forwardFoot(way.back, "Verbinden", "IconLink", () => void go(), () => busy() || typed().some((v) => !v.trim())),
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
    if (kind() === "secret") return <p class="note warn" role="alert">Das sieht nach deinem geheimen Schlüssel oder deinen Wiederherstellungswörtern aus. Gib sie nirgends ein, auch hier nicht.</p>;
    if (kind() in NAMES) return <p class="note ok" role="status">{NAMES[kind()]} erkannt.{many() && " Mit dem xpub findet die App alle Adressen dieser Wallet."}</p>;
    return kind() && <p class="note">Diese Adresse erkenne ich noch nicht. Bitcoin, Ethereum, Solana und Litecoin gehen.</p>;
  };
  const parts = {
    title: "Wallet verbinden", back: way.back,
    body: (
      <div class="stack">
        <p class="said">Die öffentliche Adresse reicht. Damit sieht die App den Stand, ausgeben kann sie nichts.</p>
        <Field label="Adresse oder xpub" glyph="IconLink" hint="Adresse oder xpub, etwa bc1…" value={address()} onChange={setAddress} />
        {told()}
        <Field label="Name" hint="Name, etwa Hardware-Wallet" value={name()} onChange={setName} />
      </div>
    ),
    foot: forwardFoot(way.back, "Verbinden", "IconLink", () => void go(), () => busy() || !chain() || secret()),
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
      title: "Welche Börse?", back: way.back,
      body: (
        <div class="stack exchanges">
          <SearchField label="Börse suchen" hint="Name deiner Börse" value={find()} onChange={setFind} />
          <Tiles groups={[""]} items={hits().map((e) => ({ id: e.id, name: e.name, group: "", mark: exchangeMark(e.name)! }))} onPick={pick} />
          <Show when={!hits().length}><p class="nothing">Diese Börse ist nicht dabei. Deine Coins kannst du über die Wallet-Adresse oder von Hand eintragen.</p></Show>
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
        <p class="said">{state.banks.some((b) => b.via === x.id && b.name !== way.bank) ? `${x.name} ist schon verbunden. Für ein weiteres Konto leg dort einen API-Key an` : `Leg bei ${x.name} einen API-Key an`} und erlaube ihm nur {x.rights ?? "das Lesen"}. So kann die App lesen, aber nichts handeln und nichts auszahlen.</p>
        <Field label="API-Key" glyph="IconKey" value={key()} onChange={setKey} />
        <Show when={x.secret !== false}><Field label="API-Secret" glyph="IconKey" secret value={secret()} onChange={setSecret} /></Show>
        <Show when={x.phrase}><Field label="Passphrase" glyph="IconKey" secret value={phrase()} onChange={setPhrase} /></Show>
        <Show when={x.hint}><p class="from">{x.hint}</p></Show>
      </div>
    ),
    foot: forwardFoot(back, "Verbinden", "IconLink", () => void go(), () => busy() || !ready()),
  };
}
