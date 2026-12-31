import { CRYPTO_MARKS } from "@glimstone/core/cryptoMarks";
import type { TileMark } from "@glimstone/core";
import { Show } from "solid-js";
import { BANK_MARKS } from "./bank-marks.ts";
import { EXCHANGE_MARKS } from "./exchange-marks.ts";
import { t } from "./i18n.ts";

/** Coins without a mark of their own show the first letters of their sign. */
export function CoinTile(props: { sign: string }) {
  const mark = () => (CRYPTO_MARKS as Record<string, TileMark>)[props.sign.toLowerCase()];
  return <Show when={mark()} fallback={<span class="tile" aria-hidden="true">{props.sign.slice(0, 3)}</span>}>{(m) => <span class="tile coin" style={{ background: m().tile, "--mark-ink": m().ink }} aria-hidden="true" innerHTML={m().svg} />}</Show>;
}

const B58 = "[1-9A-HJ-NP-Za-km-z]";
const CHAINS: [sign: string, bank: string, shape: RegExp][] = [
  ["BTC", "Bitcoin-Adresse", new RegExp(`^(bc1[0-9a-z]{20,}|BC1[0-9A-Z]{20,}|[13]${B58}{25,34}|[xyz]pub${B58}{60,})$`)],
  ["ETH", "Ethereum-Adresse", /^0x[0-9a-fA-F]{40}$/],
  ["LTC", "Litecoin-Adresse", new RegExp(`^(ltc1[0-9a-z]{20,}|LTC1[0-9A-Z]{20,}|[LM]${B58}{25,34})$`)],
  ["SOL", "Solana-Adresse", new RegExp(`^${B58}{32,44}$`)],
];
/** Which coin an address belongs to, read from its shape. QR codes often hold it in capitals, which Solana would take for its own. */
export function chainOf(text: string) {
  const hit = CHAINS.find(([, , shape]) => shape.test(text.trim()));
  return hit && { sign: hit[0], bank: hit[1] };
}
/** A private key or the words of a wallet. Whoever has them can spend the money, so they are turned away. */
export const isSecret = (text: string) => /^[xyz]prv/.test(text.trim()) || new RegExp(`^([5KL]${B58}{50,51}|(0x)?[0-9a-fA-F]{64})$`).test(text.trim()) || text.trim().split(/\s+/).length >= 6;

/** The names of its fields differ from exchange to exchange, `secret` and `phrase` say which of them it hands out. */
export interface Exchange { id: keyof typeof EXCHANGE_MARKS | "coinbase"; name: string; rights?: string; secret?: false; phrase?: true; hint?: string }
export const EXCHANGES: Exchange[] = [
  { id: "binance", name: "Binance", rights: t("“Enable Reading”") },
  { id: "btcde", name: "Bitcoin.de" },
  { id: "bitfinex", name: "Bitfinex" },
  { id: "bitget", name: "Bitget", phrase: true },
  { id: "bitpanda", name: "Bitpanda", rights: t("“Balance” and “Trading”"), secret: false },
  { id: "bitstamp", name: "Bitstamp" },
  { id: "bitvavo", name: "Bitvavo" },
  { id: "bybit", name: "Bybit" },
  { id: "coinbase", name: "Coinbase", rights: t("“View”") },
  { id: "crypto_com", name: "Crypto.com" },
  { id: "gate", name: "Gate" },
  { id: "gemini", name: "Gemini" },
  { id: "htx", name: "HTX" },
  { id: "kraken", name: "Kraken", rights: t("“Query Funds” and “Query Ledger Entries”"), hint: t("Kraken calls the API secret “Private Key”.") },
  { id: "kucoin", name: "KuCoin", phrase: true },
  { id: "okx", name: "OKX", phrase: true },
  { id: "poloniex", name: "Poloniex" },
];
const COINBASE: TileMark = { tile: "#0052FF", ink: "#FFFFFF", svg: BANK_MARKS.coinbase.replace('fill="currentColor"', 'fill="var(--mark-ink,light-dark(#0052ff,#6c9bff))"') };
export const exchangeMark = (name: string): TileMark | undefined => {
  const id = EXCHANGES.find((e) => e.name === name)?.id;
  return id && (id === "coinbase" ? COINBASE : EXCHANGE_MARKS[id]);
};
