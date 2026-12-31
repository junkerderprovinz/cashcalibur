import type { Account, AccountKind, Art, Sort } from "./data.ts";
import { t } from "./i18n.ts";

/** What the wealth is split into, each with its colour. */
export const SHARES = {
  giro: [t("Current account"), 5], karte: [t("Credit card"), 0], guthaben: [t("Online and prepaid"), 4], bar: [t("Cash"), 6], sparen: [t("Savings"), 7], vorsorge: [t("Pensions"), 2], depot: [t("Investment account"), 3], krypto: [t("Crypto"), 1], sonstiges: [t("Other"), "#8E9AAB"],
} satisfies Record<string, [name: string, tint: number | string]>;
export type Share = keyof typeof SHARES;

/** Everything an account can be said to be. Coins have their own way in. */
export const SORTS: Record<Sort, { name: string; share: Share; art: Art }> = {
  giro: { name: t("Current account"), share: "giro", art: "z-bank" },
  gemeinschaft: { name: t("Joint account"), share: "giro", art: "p-familie" },
  geschaeft: { name: t("Business account"), share: "giro", art: "n-firmenkonto" },
  kinder: { name: t("Children's account"), share: "giro", art: "kinder" },
  kreditkarte: { name: t("Credit card"), share: "karte", art: "karte-kreditkarte" },
  guthabenkarte: { name: t("Prepaid card"), share: "guthaben", art: "z-gutschein" },
  online: { name: t("Online account such as PayPal"), share: "guthaben", art: "karte-paypal" },
  bargeld: { name: t("Cash"), share: "bar", art: "boerse" },
  tagesgeld: { name: t("Instant-access savings"), share: "sparen", art: "a-tagesgeld" },
  festgeld: { name: t("Fixed-term deposit"), share: "sparen", art: "a-festgeld" },
  sparkonto: { name: t("Savings account"), share: "sparen", art: "sparen" },
  sparbuch: { name: t("Passbook savings"), share: "sparen", art: "sparen" },
  bausparen: { name: t("Home savings contract"), share: "sparen", art: "a-bausparen" },
  vl: { name: t("Employee savings scheme"), share: "sparen", art: "a-betrieb" },
  depot: { name: t("Investment account"), share: "depot", art: "depot" },
  rente: { name: t("Retirement savings"), share: "vorsorge", art: "a-rente" },
  leben: { name: t("Life insurance"), share: "vorsorge", art: "v-familie" },
  kaution: { name: t("Rental deposit"), share: "sonstiges", art: "l-kaution" },
  verliehen: { name: t("Money lent"), share: "sonstiges", art: "n-handschlag" },
  sonstiges: { name: t("Other"), share: "sonstiges", art: "z-kiste" },
};
/** The choice in runs, so that nobody has to read all of it. */
export const RUNS: [heading: string, sorts: Sort[]][] = [
  [t("For everyday"), ["giro", "bargeld", "kreditkarte", "gemeinschaft", "geschaeft", "kinder", "online"]],
  [t("For saving"), ["tagesgeld", "festgeld", "sparkonto", "sparbuch", "bausparen", "vl", "depot"]],
  [t("For later and everything else"), ["rente", "leben", "kaution", "verliehen", "guthabenkarte", "sonstiges"]],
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
