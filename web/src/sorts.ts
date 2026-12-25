import type { Account, AccountKind, Art, Sort } from "./data.ts";

/** What the wealth is split into, each with its colour. */
export const SHARES = {
  giro: ["Girokonto", 5], karte: ["Kreditkarte", 0], guthaben: ["Guthaben", 4], bar: ["Bargeld", 6], sparen: ["Sparen", 7], vorsorge: ["Vorsorge", 2], depot: ["Depot", 3], krypto: ["Krypto", 1], sonstiges: ["Sonstiges", "#8E9AAB"],
} satisfies Record<string, [name: string, tint: number | string]>;
export type Share = keyof typeof SHARES;

/** Everything an account can be said to be. Coins have their own way in. */
export const SORTS: Record<Sort, { name: string; share: Share; art: Art }> = {
  giro: { name: "Girokonto", share: "giro", art: "z-bank" },
  gemeinschaft: { name: "Gemeinschaftskonto", share: "giro", art: "p-familie" },
  geschaeft: { name: "Geschäftskonto", share: "giro", art: "n-firmenkonto" },
  kinder: { name: "Kinderkonto", share: "giro", art: "kinder" },
  kreditkarte: { name: "Kreditkarte", share: "karte", art: "karte-kreditkarte" },
  guthabenkarte: { name: "Guthabenkarte", share: "guthaben", art: "z-gutschein" },
  online: { name: "Online-Konto wie PayPal", share: "guthaben", art: "karte-paypal" },
  bargeld: { name: "Bargeld", share: "bar", art: "boerse" },
  tagesgeld: { name: "Tagesgeld", share: "sparen", art: "a-tagesgeld" },
  festgeld: { name: "Festgeld", share: "sparen", art: "a-festgeld" },
  sparkonto: { name: "Sparkonto", share: "sparen", art: "sparen" },
  sparbuch: { name: "Sparbuch", share: "sparen", art: "sparen" },
  bausparen: { name: "Bausparvertrag", share: "sparen", art: "a-bausparen" },
  vl: { name: "Vermögenswirksame Leistungen", share: "sparen", art: "a-betrieb" },
  depot: { name: "Depot", share: "depot", art: "depot" },
  rente: { name: "Altersvorsorge", share: "vorsorge", art: "a-rente" },
  leben: { name: "Lebensversicherung", share: "vorsorge", art: "v-familie" },
  kaution: { name: "Mietkaution", share: "sonstiges", art: "l-kaution" },
  verliehen: { name: "Verliehenes Geld", share: "sonstiges", art: "n-handschlag" },
  sonstiges: { name: "Sonstiges", share: "sonstiges", art: "z-kiste" },
};
/** The choice in runs, so that nobody has to read all of it. */
export const RUNS: [heading: string, sorts: Sort[]][] = [
  ["Für den Alltag", ["giro", "bargeld", "kreditkarte", "gemeinschaft", "geschaeft", "kinder", "online"]],
  ["Zum Sparen", ["tagesgeld", "festgeld", "sparkonto", "sparbuch", "bausparen", "vl", "depot"]],
  ["Für später und alles andere", ["rente", "leben", "kaution", "verliehen", "guthabenkarte", "sonstiges"]],
];

const PLAIN: Record<Exclude<AccountKind, "krypto">, Sort> = { giro: "giro", sparen: "sparkonto", depot: "depot", bar: "bargeld" };
/** The sort to show for an account without coins. Where nothing tells, it is the plain one of its kind. */
export const sortOf = (a: Pick<Account, "sort" | "kind">): Sort => a.sort ?? PLAIN[a.kind as keyof typeof PLAIN];
export const shareOf = (a: Account): Share => (a.kind === "krypto" ? "krypto" : SORTS[sortOf(a)].share);

const WORDS: [Sort, RegExp][] = [
  ["guthabenkarte", /guthabenkarte|prepaid/], ["kreditkarte", /kreditkarte|credit card|american express/], ["online", /paypal|skrill/], ["bausparen", /bauspar/], ["festgeld", /festgeld|termingeld/], ["tagesgeld", /tagesgeld/],
  ["kaution", /kaution/], ["vl", /vermögenswirksam/], ["rente", /altersvorsorge|riester|rürup/], ["leben", /lebensversicherung/], ["verliehen", /verliehen/], ["depot", /^(?!.*verrechnung).*depot/], ["sparbuch", /sparbuch/],
  ["sparkonto", /spar|rücklage|notgroschen/], ["geschaeft", /geschäftskonto/], ["gemeinschaft", /gemeinschaftskonto/], ["kinder", /kinderkonto|taschengeld/], ["giro", /giro/],
];
/** The sort a name makes plain, by the same words as on the server. A Sparkasse or a Sparda-Bank does not make it savings. */
export function guessSort(name: string): Sort | undefined {
  const bare = name.toLowerCase().replace("bausparkasse", "bauspar").replace(/sparkasse|sparda/g, "");
  return WORDS.find(([, words]) => words.test(bare))?.[0];
}

const EVERYDAY: Partial<Record<Sort, number>> = { giro: 0, gemeinschaft: 0, geschaeft: 1, guthabenkarte: 1, online: 1, bargeld: 2, sonstiges: 2, tagesgeld: 2, sparkonto: 2, sparbuch: 2 };
/** How well money can be spent from an account, the best first. Nothing for what never pays for the everyday, such as a credit card, which only owes. */
export const everyday = (a: Account) => (a.kind === "krypto" ? undefined : EVERYDAY[sortOf(a)]);
