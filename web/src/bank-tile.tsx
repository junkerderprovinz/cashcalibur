import { CRYPTO_MARKS as C } from "@glimstone/core/cryptoMarks";
import { Show, type JSX } from "solid-js";
import { BANK_MARKS as M } from "./bank-marks.ts";
import { EXCHANGES, exchangeMark } from "./coins.tsx";
import { ARTS, PICTURES, plainName, type Account, type Art } from "./data.ts";
import { Glyph } from "./glyph.tsx";
import { RESERVE } from "./reserve-list.ts";
import { Picture } from "./ui.tsx";

/** The colours and the mark a bank is known by. `word` is its name as the bank writes it. */
export interface Look { ground: string; ink: string; text?: string; mark?: string; word?: string; plain?: boolean }
const LOOKS: Record<string, Look> = {
  Raiffeisenbank: { ground: "#FFE800", ink: "#1C1B1A", mark: M.raiffeisenMark },
  comdirect: { ground: "#33383D", ink: "#FFF500", text: "#FFFFFF", mark: M.comdirectMark, word: M.comdirectWord },
  "Trade Republic": { ground: "#E9E8E4", ink: "#0C0C0C", mark: M.tradeMark, word: M.tradeWord, plain: true },
  N26: { ground: "#36A18B", ink: "#FFFFFF", mark: M.n26 },
  Revolut: { ground: "#191C1F", ink: "#FFFFFF", mark: M.revolut },
  bunq: { ground: "#1B1B1B", ink: "#FFFFFF", mark: M.bunq },
  ...Object.fromEntries(EXCHANGES.map(({ name }) => { const m = exchangeMark(name)!; return [name, { ground: m.tile!, ink: m.ink!, mark: m.svg }]; })),
  "Bitcoin-Adresse": { ground: "#F7931A", ink: "#1C1300", mark: C.btc.svg },
  "Ethereum-Adresse": { ground: "#4358B8", ink: "#FFFFFF", mark: C.eth.svg },
  "Solana-Adresse": { ground: "#4B2A85", ink: "#FFFFFF", mark: C.sol.svg },
  "Litecoin-Adresse": { ground: "#345D9D", ink: "#FFFFFF", mark: C.ltc.svg },
};
const OTHER: Look = { ground: "#2F4A63", ink: "#FFFFFF" };
const HAND: Look = { ground: "#5B4632", ink: "#FFFFFF" };
/** What stands where an account kept by hand has no bank. */
export const HAND_BANK = "Von Hand";
/** A name with a number behind it is written out, since the lettering of the bank leaves the number away. */
const lookFor = (bank: string): Look | undefined => LOOKS[bank] ?? (LOOKS[plainName(bank)] && { ...LOOKS[plainName(bank)], word: undefined });
export const lookOf = (bank: string | null) => (bank === null ? HAND : (lookFor(bank) ?? OTHER));
export const paint = (l: Look): JSX.CSSProperties => ({ "--bank": l.ground, "--bank-ink": l.ink, "--bank-text": l.text ?? l.ink, "--mark-ink": l.ink, "--mark-cut": l.ground });
export const bankMark = (bank: string) => LOOKS[bank]?.mark;
export const bankTile = (bank: string) => { const l = lookFor(bank); return l?.mark ? { svg: l.mark, tile: l.ground, ink: l.ink } : undefined; };

export const Svg = (props: { code: string; class: string }) => <span class={props.class} aria-hidden="true" innerHTML={props.code} />;

const CARD_ARTS = RESERVE.find(([g]) => g === "Zahlungskarten")![1].map(([art, name, words]): [Art, string] => [art, `${name.toLowerCase()} ${words}`]);
/** Pictures that suit an account, with the words that lead to them. They come first in the choice. */
const ACCOUNT_ARTS: [Art, string][] = [
  ["boerse", "bargeld bar portemonnaie geldbörse brieftasche"], ["sparen", "sparbuch sparen sparschwein sparkonto"], ["tresor", "tresor safe rücklage notgroschen"], ["geldsack", "erspartes geld"], ["scheine", "scheine"],
  ["z-bank", "girokonto konto bank"], ["p-familie", "gemeinschaftskonto gemeinsam familie"], ["n-firmenkonto", "geschäftskonto firma firmenkonto"], ["a-tagesgeld", "tagesgeld"], ["a-festgeld", "festgeld termingeld"], ["a-bausparen", "bausparen bausparer bausparvertrag"], ["a-betrieb", "vermögenswirksame betriebsrente"],
  ["a-rente", "rente altersvorsorge riester"], ["v-familie", "lebensversicherung"], ["l-kaution", "kaution mietkaution"], ["n-handschlag", "verliehen verliehenes"], ["z-gutschein", "guthabenkarte"], ["z-kiste", "sonstiges"],
  ["karten", "karte karten"], ...CARD_ARTS, ["kassenkarte", "kundenkarte"], ["geschenke", "gutschein geschenk"], ["krypto", "krypto bitcoin wallet"], ["depot", "depot aktien fonds"], ["kinder", "taschengeld kind kinder"], ["wohnen", "haushaltskasse haushalt wohnung"],
  ["reisen", "urlaub reise urlaubskasse"], ["feier", "feier verein kasse"], ["auto", "auto"], ["kredit", "kredit darlehen schulden"],
];
export const guessAccount = (name: string): Art | undefined => {
  const words = name.toLowerCase().split(/[^\p{L}]+/u).filter((w) => w.length > 2);
  return ACCOUNT_ARTS.find(([, all]) => all.split(" ").some((a) => words.some((w) => w === a || (w.length > 4 && a.startsWith(w)) || (a.length > 4 && w.startsWith(a)))))?.[0];
};
const EVERY = [...RESERVE.flatMap(([, l]) => l), ...PICTURES];
export const ACCOUNT_PICTURES: typeof ARTS = [...ACCOUNT_ARTS.map(([art, words]): (typeof ARTS)[number] => { const [, name, more] = EVERY.find((p) => p[0] === art)!; return [art, name, `${more} ${words}`]; }), ...PICTURES.filter((p) => !ACCOUNT_ARTS.some(([a]) => a === p[0]))];

export const AccountTile = (props: { a: Account }) => <BankTile bank={props.a.bank} art={props.a.art} />;
export function BankTile(props: { bank: string | null; art?: Art }) {
  const mark = () => lookOf(props.bank).mark;
  return (
    <span class="tile bank" style={paint(lookOf(props.bank))} aria-hidden="true">
      <Show when={props.bank !== null} fallback={<Picture art={props.art ?? "boerse"} />}>
        <Show when={mark()} fallback={<Glyph name="IconBank" size={20} />}>{(code) => <Svg code={code()} class="bank-mark" />}</Show>
      </Show>
    </span>
  );
}
