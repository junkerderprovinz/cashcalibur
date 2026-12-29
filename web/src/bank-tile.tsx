import { CRYPTO_MARKS as C } from "@glimstone/core/cryptoMarks";
import { Show, type JSX } from "solid-js";
import { GROUNDS } from "./account-grounds.ts";
import { BANK_MARKS as M } from "./bank-marks.ts";
import { EXCHANGES, exchangeMark } from "./coins.tsx";
import { ARTS, PICTURES, plainName, type Account, type Art } from "./data.ts";
import { Glyph } from "./glyph.tsx";
import { RESERVE } from "./reserve-list.ts";
import { SORTS, guessSort, sortOf } from "./sorts.ts";
import { Tile } from "./ui.tsx";

/** The colours and the mark a bank is known by. `word` is its name as the bank writes it. */
export interface Look { ground: string; ink: string; text?: string; mark?: string; word?: string }
const LOOKS: Record<string, Look> = {
  Raiffeisenbank: { ground: "#FFE800", ink: "#1C1B1A", mark: M.raiffeisenMark },
  comdirect: { ground: "#33383D", ink: "#FFF500", text: "#FFFFFF", mark: M.comdirectMark, word: M.comdirectWord },
  "Trade Republic": { ground: "#E9E8E4", ink: "#0C0C0C", mark: M.tradeMark, word: M.tradeWord },
  N26: { ground: "#36A18B", ink: "#FFFFFF", mark: M.n26 },
  Revolut: { ground: "#191C1F", ink: "#FFFFFF", mark: M.revolut },
  bunq: { ground: "#1B1B1B", ink: "#FFFFFF", mark: M.bunq },
  Sparkasse: { ground: "#EE0000", ink: "#FFFFFF", mark: M.sparkasse },
  Volksbank: { ground: "#0A438A", ink: "#FFFFFF", mark: M.volksbank },
  Commerzbank: { ground: "#FFCC33", ink: "#161616", mark: M.commerzbank },
  "Deutsche Bank": { ground: "#0018A8", ink: "#FFFFFF", mark: M.deutschebank },
  Postbank: { ground: "#FFCC01", ink: "#010166", mark: M.postbank },
  DKB: { ground: "#0F73C2", ink: "#FFFFFF", mark: M.dkb, word: M.dkb },
  ING: { ground: "#FF6200", ink: "#161616", mark: M.ing },
  HypoVereinsbank: { ground: "#E2001A", ink: "#FFFFFF", mark: M.hypovereinsbank },
  Santander: { ground: "#EC0000", ink: "#FFFFFF", mark: M.santander },
  TARGOBANK: { ground: "#002C57", ink: "#FFFFFF", mark: M.targobank },
  norisbank: { ground: "#FD5000", ink: "#000120", mark: M.norisbank },
  Consorsbank: { ground: "#067DA1", ink: "#FFFFFF", mark: M.consorsbank },
  GLS: { ground: "#00D75C", ink: "#001472", mark: M.gls },
  "Sparda-Bank": { ground: "#0066B4", ink: "#FFFFFF", mark: M.sparda },
  "PSD Bank": { ground: "#008055", ink: "#FFFFFF", mark: M.psd },
  "1822direkt": { ground: "#00386A", ink: "#FFFFFF", mark: M.direkt1822 },
  Tomorrow: { ground: "#FF8454", ink: "#161616", mark: M.tomorrow },
  "C24 Bank": { ground: "#0949CF", ink: "#FFFFFF", mark: M.c24 },
  Klarna: { ground: "#FFA8CD", ink: "#0B051D", mark: M.klarna },
  PayPal: { ground: "#003087", ink: "#FFFFFF", mark: M.paypal },
  Wise: { ground: "#9FE870", ink: "#163300", mark: M.wise },
  Barclays: { ground: "#00395D", ink: "#00AEEF", text: "#FFFFFF", mark: M.barclays },
  "Scalable Capital": { ground: "#101112", ink: "#28EBCF", text: "#FFFFFF", mark: M.scalable },
  ...Object.fromEntries(EXCHANGES.map(({ name }) => { const m = exchangeMark(name)!; return [name, { ground: m.tile!, ink: m.ink!, mark: m.svg }]; })),
  "Bitcoin-Adresse": { ground: "#F7931A", ink: "#161616", mark: C.btc.svg },
  "Ethereum-Adresse": { ground: "#4358B8", ink: "#FFFFFF", mark: C.eth.svg },
  "Solana-Adresse": { ground: "#4B2A85", ink: "#FFFFFF", mark: C.sol.svg },
  "Litecoin-Adresse": { ground: "#345D9D", ink: "#FFFFFF", mark: C.ltc.svg },
};
/** Banks that go by several names, as the lists of FinTS and Enable Banking write them. The first that fits counts, and those of South Tyrol have marks of their own that are not here. */
const NAMES: [RegExp, string][] = [
  [/südtiroler/i, ""], [/comdirect/i, "comdirect"], [/1822direkt/i, "1822direkt"], [/^postbank\b/i, "Postbank"], [/^commerzbank\b/i, "Commerzbank"], [/^deutsche bank\b/i, "Deutsche Bank"], [/^(deutsche kreditbank|dkb)\b/i, "DKB"], [/^ing\b(?!\.)/i, "ING"],
  [/hypovereinsbank|^unicredit\b/i, "HypoVereinsbank"], [/(?<!bau)sparkassen?(?!\p{L})/iu, "Sparkasse"], [/volksbank(en)?(?!\p{L})|volks- |\bvr[- ]?bank(verein)?(?!\p{L})/iu, "Volksbank"], [/raiffeisen(bk|\p{L}*(bank|banken|kasse))?(?!\p{L})/iu, "Raiffeisenbank"],
  [/^(banco )?santander\b/i, "Santander"], [/^targobank\b/i, "TARGOBANK"], [/^norisbank\b/i, "norisbank"], [/consorsbank/i, "Consorsbank"], [/^gls\b/i, "GLS"], [/^sparda-/i, "Sparda-Bank"], [/^psd bank\b/i, "PSD Bank"],
  [/^tomorrow\b/i, "Tomorrow"], [/^c24\b/i, "C24 Bank"], [/^klarna\b/i, "Klarna"], [/^paypal\b/i, "PayPal"], [/^wise\b/i, "Wise"], [/^barclays\b/i, "Barclays"], [/^scalable\b/i, "Scalable Capital"],
  [/^trade republic\b/i, "Trade Republic"], [/^n26\b/i, "N26"], [/^revolut\b/i, "Revolut"], [/^bunq\b/i, "bunq"],
];
const OTHER: Look = { ground: "#2F4A63", ink: "#FFFFFF" };
/** What stands where an account kept by hand has no bank. */
export const HAND_BANK = "Von Hand";
/** Any name but the bank's own is written out, since the lettering of the bank leaves the rest away. */
const lookFor = (bank: string): Look | undefined => {
  if (LOOKS[bank]) return LOOKS[bank];
  const look = LOOKS[plainName(bank)] ?? LOOKS[NAMES.find(([shape]) => shape.test(bank))?.[1] ?? ""];
  return look && { ...look, word: undefined };
};
export const lookOf = (bank: string) => lookFor(bank) ?? OTHER;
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

/** What the look of an account depends on, which is known before there is one. */
type Seen = Pick<Account, "name" | "bank" | "kind" | "sort" | "art">;
export const accountArt = (a: Seen): Art => a.art ?? SORTS[sortOf(a)]?.art ?? "boerse";
const UNDER = new Map(GROUNDS.flatMap(([ground, ink, arts]) => arts.split(" ").map((art): [Art, Look] => [art, { ground, ink }])));
const startsWith = (text: string, name: string) => text.toLowerCase().startsWith(name.toLowerCase()) && !/\p{L}/u.test(text.charAt(name.length));
/** The brand a name bears as a word of its own, at its start or behind others as in „Mein PayPal“. */
const brandIn = (name: string) => {
  for (const { index } of name.matchAll(/(?<!\S)\S/g)) {
    const rest = name.slice(index);
    const brand = NAMES.find(([shape]) => shape.test(rest))?.[1] ?? EXCHANGES.find((e) => startsWith(rest, e.name))?.name;
    if (brand !== undefined) return brand;
  }
};
/** Whether the picture is one the name or the sort brought along, so that nobody chose it. */
const isGuessed = (a: Seen) => !a.art || [guessAccount(a.name), SORTS[guessSort(a.name) ?? sortOf(a)]?.art, SORTS[sortOf(a)]?.art].includes(a.art);
const brandLook = (a: Seen): Look | undefined => {
  const brand = isGuessed(a) ? brandIn(a.name) : undefined;
  return brand ? { ...LOOKS[brand], word: a.name === brand ? LOOKS[brand].word : undefined } : undefined;
};
/** The colours and the mark of an account: those of its bank, of the brand it is named after, or what suits its picture. */
export const accountLook = (a: Seen): Look => (a.bank === null ? (brandLook(a) ?? UNDER.get(accountArt(a)) ?? OTHER) : lookOf(a.bank));
/** Whether an account shows a picture of ours instead of a mark. */
export const isPictured = (a: Seen) => a.bank === null && !accountLook(a).mark;
/** What stands large and faint behind an account: its mark, its picture, or the sign of any bank. */
export const backdrop = (a: Seen): { mark?: string; art?: Art; glyph?: string } => {
  const { mark } = accountLook(a);
  return mark ? { mark } : a.bank === null ? { art: accountArt(a) } : { glyph: "IconBank" };
};

export const AccountTile = (props: { a: Seen }) => <Show when={isPictured(props.a)} fallback={<LookTile look={accountLook(props.a)} />}><Tile art={accountArt(props.a)} /></Show>;
export const BankTile = (props: { bank: string }) => <LookTile look={lookOf(props.bank)} />;
const LookTile = (props: { look: Look }) => (
  <span class="tile bank" style={paint(props.look)} aria-hidden="true">
    <Show when={props.look.mark} fallback={<Glyph name="IconBank" size={20} />}>{(code) => <Svg code={code()} class="bank-mark" />}</Show>
  </span>
);
