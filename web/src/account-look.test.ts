import { expect, test, vi } from "vitest";
import { ACCOUNT_PICTURES, accountArt, accountLook, backdrop, isPictured, lookOf, type Look } from "./bank-tile.tsx";
import type { Account } from "./data.ts";
import { RESERVE } from "./reserve-list.ts";

vi.mock("./ui.tsx", () => ({}));
vi.mock("./glyph.tsx", () => ({}));

const byHand = (name: string, more: Partial<Account> = {}): Account => ({ id: "1", holder: "1", name, bank: null, connected: false, balance: 0, kind: "giro", ...more });
const under = (art: string) => accountLook(byHand("Konto", { art }));
const ARTS = [...new Set([...ACCOUNT_PICTURES.map(([art]) => art), ...RESERVE.flatMap(([, list]) => list.map(([art]) => art)), ...Object.keys(import.meta.glob("../public/kat/weich-*.webp")).map((path) => path.match(/weich-(.+)\.webp$/)![1])])];

type Rgb = [number, number, number];
const rgb = (code: string) => [1, 3, 5].map((i) => parseInt(code.slice(i, i + 2), 16) / 255) as Rgb;
const mix = (a: Rgb, b: Rgb, share: number) => a.map((x, i) => x * share + b[i] * (1 - share)) as Rgb;
const luminance = (c: Rgb) => { const [r, g, b] = c.map((x) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (a: Rgb, b: Rgb) => { const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y); return (high + 0.05) / (low + 0.05); };
/** The card runs from a lighter to a darker shade of its ground, and its small lines are printed at 80 percent. */
const readable = (look: Look) => {
  const [ground, ink] = [rgb(look.ground), rgb(look.text ?? look.ink)];
  return Math.min(...[mix(ground, [1, 1, 1], 0.88), ground, mix(ground, [0, 0, 0], 0.92)].flatMap((shade) => [contrast(ink, shade), contrast(mix(ink, shade, 0.8), shade)]));
};

test("words can be read on the colour under every picture", () => {
  expect(ARTS.length).toBeGreaterThan(800);
  expect(ARTS.filter((art) => under(art).ground === lookOf("Meine Bank").ground)).toEqual([]);
  expect(ARTS.filter((art) => !(readable(under(art)) >= 4.5))).toEqual([]);
});
test("pictures lie on many different colours", () => {
  const all = Map.groupBy(ARTS, (art) => under(art).ground);
  expect(all.size).toBeGreaterThan(15);
  for (const [ground, arts] of all) expect(arts.length / ARTS.length, ground).toBeLessThan(0.2);
  expect(new Set(["boerse", "wohnen", "karte-kreditkarte", "l-kaution", "a-tagesgeld", "sparen"].map((art) => under(art).ground)).size).toBe(6);
});
test("an account without a picture gets that of its sort, and a purse where it has none", () => {
  expect(accountArt(byHand("Konto", { sort: "tagesgeld" }))).toBe("a-tagesgeld");
  expect(accountArt(byHand("Konto"))).toBe("z-bank");
  expect(accountArt(byHand("Konto", { kind: "krypto" }))).toBe("boerse");
  expect(accountLook(byHand("Konto", { sort: "tagesgeld" }))).toEqual(under("a-tagesgeld"));
  expect(isPictured(byHand("Konto"))).toBe(true);
});
test("an account kept by hand that bears a brand's name looks like the brand", () => {
  const brands: [string, string][] = [
    ["PayPal", "PayPal"], ["paypal", "PayPal"], ["Mein PayPal", "PayPal"], ["PayPal Freunde", "PayPal"], ["Klarna", "Klarna"], ["Wise", "Wise"], ["Revolut", "Revolut"], ["N26 Tagesgeld", "N26"], ["Depot ING", "ING"], ["Girokonto DKB", "DKB"],
    ["Sparkasse Urlaub", "Sparkasse"], ["Kreissparkasse Köln", "Sparkasse"], ["VR-Bank Giro", "Volksbank"], ["Raiffeisenbank", "Raiffeisenbank"], ["Kraken", "Kraken"], ["Bitpanda Wallet", "Bitpanda"], ["comdirect", "comdirect"],
  ];
  for (const [name, brand] of brands) {
    expect(accountLook(byHand(name)).mark, name).toBe(lookOf(brand).mark);
    expect(accountLook(byHand(name)).ground, name).toBe(lookOf(brand).ground);
    expect(isPictured(byHand(name)), name).toBe(false);
  }
  expect(accountLook(byHand("comdirect")).word).toBeTruthy();
  expect(accountLook(byHand("comdirect Urlaub")).word).toBeUndefined();
});
test("a name that is no brand keeps its picture", () => {
  for (const name of ["Kreditkarte", "Haushaltskonto", "Bargeld", "Mietkaution", "Sparschwein", "Sparbuch", "Bausparkasse", "Sparkassenplatz 3", "Kaution Raiffeisenstraße", "Volksbankweg", "Otherwise", "Ingrid", "Ing. Huber", "Südtiroler Sparkasse", "Konto Südtiroler Volksbank", "Krakenhaus", ""]) expect(isPictured(byHand(name)), name).toBe(true);
});
test("a guessed picture gives way to the brand and a chosen one stays", () => {
  expect(isPictured(byHand("PayPal", { art: "karte-paypal", sort: "online" }))).toBe(false);
  expect(isPictured(byHand("N26", { art: "boerse", sort: "bargeld" }))).toBe(false);
  expect(isPictured(byHand("ING", { art: "z-bank", sort: "giro" }))).toBe(false);
  expect(isPictured(byHand("Sparkasse Urlaub", { art: "reisen", sort: "sparkonto" }))).toBe(false);
  expect(isPictured(byHand("PayPal", { art: "t-katze", sort: "online" }))).toBe(true);
  expect(accountLook(byHand("PayPal", { art: "t-katze", sort: "online" }))).toEqual(under("t-katze"));
});
test("every account has something large behind it, connected or not", () => {
  expect(backdrop(byHand("Depot", { bank: "Trade Republic" }))).toEqual({ mark: lookOf("Trade Republic").mark });
  expect(backdrop(byHand("PayPal"))).toEqual({ mark: lookOf("PayPal").mark });
  expect(backdrop(byHand("Haushaltskasse", { art: "wohnen" }))).toEqual({ art: "wohnen" });
  expect(backdrop(byHand("Giro", { bank: "Meine Bank" }))).toEqual({ glyph: "IconBank" });
});
test("a connected account keeps the look of its bank, whatever it is called", () => {
  const a = byHand("PayPal", { bank: "Meine Bank" });
  expect(accountLook(a)).toEqual(lookOf("Meine Bank"));
  expect(isPictured(a)).toBe(false);
});
