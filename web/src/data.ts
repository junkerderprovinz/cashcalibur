import { BASE, INCOME, OPTIONAL, TRANSFER, UNSPENT, type Entry, type Kind } from "./catalog.ts";

export { INCOME, TRANSFER };

export interface Booking {
  id: string;
  day: string;
  /** Empty for a correction. */
  name: string;
  amount: number;
  /** The original sum where that is in another currency. */
  raw?: number;
  currency?: string;
  category: string | null;
  sub?: string;
  account: string;
  contract?: string;
  /** Written by the user. Empty means they removed what the assistant had put there. */
  note?: string;
  /** What the bank passes on beside the name. */
  purpose?: string;
  /** What the assistant makes of the purpose. */
  hint?: string;
  /** Moves and whatever the user does not want to count as spent. */
  aside?: boolean;
  /** Entered by the user. */
  own?: boolean;
  /** Both accounts of a transfer, from where to where. Null for one the person does not see. */
  route?: [from: string | null, to: string | null];
  /** Brings an account kept by hand back in line with what is really there. */
  fix?: boolean;
  /** One of several parts a booking was divided into: the id and the amount of the whole. */
  split?: { id: string; sum: number };
  /** The purchase this money comes back for. Empty means the user said there is none. */
  refundOf?: string;
  /** The collection it belongs to, beside its category. Empty means the user took it out, so no rule puts it back. */
  project?: string;
  /** The picture the user gave it, and the one the assistant found for its hint. */
  art?: Art;
  hintArt?: Art;
  /** Whether the photo of a receipt hangs on it. */
  receipt?: boolean;
  /** The last day of the guarantee on what was bought. Only a booking with a receipt has one. */
  guarantee?: string;
  /** Whether it goes into the user's tax return, where that is not what they said of its category. */
  tax?: boolean;
  /** What other people bear of it. */
  others?: number;
  /** The category the assistant suggests. */
  idea?: { category: string; sub?: string };
  /** The share or fund a payout belongs to. */
  position?: string;
}
/** What is expected within the next weeks. `due` is its regular day, which lies before `day` once it is late. */
export type Expected = Pick<Booking, "id" | "day" | "name" | "amount" | "category" | "sub" | "contract"> & { account: string; due: string };
export type Art = string;
export interface Sub { name: string; art: Art | null; tax?: boolean }
/** A place in the palette, or a colour of its own as a hex. */
export type Tint = number | string;
/** `words` tells the assistant what belongs here, and `tax` gathers it for the user's tax return. Without an `id` it is about to be added. */
export interface Category { id?: string; name: string; limit: number | null; tax?: boolean; art: Art | null; hue: Tint; subs: Sub[]; kind?: Kind; words: string }
/** What an account is, for the split of the wealth. The server guesses it where nobody has said it. */
export type AccountKind = "giro" | "sparen" | "depot" | "krypto" | "bar";
export type Sort = "giro" | "gemeinschaft" | "geschaeft" | "kinder" | "kreditkarte" | "guthabenkarte" | "online" | "bargeld" | "tagesgeld" | "festgeld" | "sparkonto" | "sparbuch" | "bausparen" | "vl" | "depot" | "rente" | "leben" | "kaution" | "verliehen" | "sonstiges";
/** An account without a bank is kept by hand. */
/** `bank` keeps its name where the bank has stopped bringing the account, with `connected` off. `rates` says what one unit of the other currencies in it is worth. */
/** `meant` is what others have put aside on it for goals of their own. */
/** `holder` is the person it belongs to. Only they are told in `shared` who else sees it, in `asked` who has not answered yet, and in `declined` who does not want to see it.
 *  `withheld` says that the holder keeps the assistant away from it. */
export interface Account { id: string; holder: string; shared?: string[]; asked?: string[]; declined?: string[]; name: string; bank: string | null; connected: boolean; balance: number; meant?: number; rates?: Record<string, number>; kind: AccountKind; sort?: Sort; coins?: [sign: string, amount: number][]; address?: string; art?: Art; archived?: boolean; withheld?: boolean }
/** An account that the person in `from` would like to show the user. */
export interface Offer { account: string; name: string; from: string }
/** What is paid between an account of mine and one that somebody else shares with me. `moves` says whether those are transfers, null until I have said so. */
export interface Crossing { account: string; other: string; moves: boolean | null; bookings: string[] }
/** `via` is a way or the exchange it comes from, `until` the day the user has to allow the access again. While `loading`, older bookings are still on their way.
 *  A bank that is `givenUp` has refused so often that the server waits for the user. */
export interface Bank { name: string; via: string; until: string | null; synced: string | null; trouble: string | null; loading?: boolean; givenUp?: boolean }
/** A second login at the same bank gets a number behind the name. */
export const plainName = (bank: string) => bank.replace(/ \d+$/, "");
/** `api` is a key of an exchange that may only read, `address` a wallet looked up by what is public about it. */
export type BankWay = "enable" | "fints" | "api" | "address" | "simplefin" | "lunchflow" | "snaptrade" | "akahu" | "pluggy" | "up" | "monobank";
export interface Coin { name: string; price: number; at: string }
/** `pays` lists the months of a payout and what one piece brings each time. */
export interface Position { id: string; account: string; name: string; isin: string; pieces: number; price: number; paid: number | null; pays: { months: number[]; each: number } }
/** Money put aside for something, as a part of what lies on an account. `feeds` are the recurring bookings that add to it by themselves. */
/** In a common goal, `saved`, `monthly`, `account` and `feeds` are about the user's own part, which can lie on no account. */
export interface Goal { id: string; name: string; art: Art; target: number; saved: number; monthly: number; account: string | null; feeds?: Feed[]; joint?: Joint }
/** What everybody who saves for a common goal knows of the others. `owner` shares it, and it is reached in the month `end`. */
export interface Joint { owner: string; people: { person: string; saved: number; day?: string }[]; end: string | null }
export interface Feed { key: string; amount: number }
/** What a letter to the other side of a contract needs. */
export interface Papers { customer?: string; number?: string; company?: string; street?: string; town?: string }
export interface Me { name: string; street: string; town: string }
/** `less` keeps the end and lowers the rate, `sooner` keeps the rate and ends earlier. */
export interface Extra { day: string; amount: number; mode: "less" | "sooner" }
/** What a payee takes every month, last on `day`. */
export interface Debit { name: string; amount: number; day: string; category?: string; sub?: string }
/** `rate` is the interest of a year in percent, `pay` the first monthly payment, `from` its month. What is left follows from these. */
export interface Loan { id: string; name: string; art: Art; sum: number; rate: number; pay: number; from: string; extras: Extra[];
  /** What it can be tied to, for as long as none of its debits is known. */
  debits?: Debit[]; theirs?: boolean }
/** Bookings of any category that belong together, such as those of one holiday. */
export interface Project { id: string; name: string; art: Art; from: string; to: string; budget: number | null;
  /** Bookings with one of these words come in by themselves, `early` also those from before its first day. */
  words?: string[]; early?: boolean; theirs?: boolean }
/** The months from one debit to the next. */
export type Rhythm = number;
/** One that is only offered has no `id`. `remindIn` says how long before the deadline the reminder comes. Without a deadline it counts from the day in `remindFrom`.
 *  `amount` is what one debit takes, `every` how many months lie between two, `from` the month of the first. `reserve` puts a yearly one aside month by month,
 *  and `saved` is what that has come to. `start` is the day it began, `term` how many months it runs at least from there. `next` is the regular day of the next debit, which is missing after the last one. */
/** `with` says who bears how much of every debit, for whoever has it shared, and `theirs` that only whoever made it can change it. `fitting` has the bookings that may belong to it as well. */
export interface Contract { id?: string; name: string; amount: number; before?: { amount: number; until: string }; day: number; category: string | null; sub?: string; from: string; until?: string; every?: Rhythm; reserve?: boolean; saved?: number; next?: string; start?: string; term?: number; notice: string; remind: boolean; remindIn?: string; remindFrom?: string; papers?: Papers; account?: string; with?: Portion[]; theirs?: boolean; fitting?: string[] }
/** Who fills in a category by itself: every booking whose name contains `name` or one of the words in `also`. */
export interface Rule { id: string; name: string; also?: string[]; category: string; sub?: string; by: "ki" | "du" }
/** Somebody who uses this app. `joined` is false until the invitation is accepted. `photo` names their picture and changes with every new one. If they built it here, `figure` says from what. */
export interface Person { id: string; name: string; owner: boolean; joined: boolean; figure?: Figure; photo?: string }
/** What a person was built from: the part or the colour chosen in each group. */
export type Figure = Record<string, string>;

/** Something one person paid for several, with `with` for the payer alone and `booking` for whoever sees the account. */
export interface Expense { id: string; day: string; name: string; amount: number; payer: string; art: Art | null; mine: number; booking?: string; with?: Portion[] }
export interface Portion { person: string; amount: number }
export interface Transfer { from: string; to: string; amount: number }
/** Money that went from one to the other, with the booking it arrived with for whoever got it. */
export interface Settlement extends Transfer { id: string; day: string; booking?: string }
/** What people pay for each other, and the transfers that would make everybody even. */
export interface Pot { expenses: Expense[]; transfers: Transfer[]; settlements: Settlement[] }

export const ARTS: [id: Art, name: string, words: string][] = [
  ["wohnen", "Haus", "haus wohnung wohnen miete heim"], ["lebensmittel", "Einkaufskorb", "lebensmittel einkauf supermarkt nahrung"], ["restaurant", "Burger", "restaurant essen imbiss lieferdienst"], ["cafe", "Kaffee", "café cafe kaffee bäcker frühstück"],
  ["unterwegs", "Bus", "unterwegs bus verkehr mobil"], ["auto", "Auto", "auto kfz fahrzeug wagen werkstatt"], ["tanken", "Zapfsäule", "tanken benzin sprit"], ["bahn", "Zug", "bahn zug bahnfahrt"], ["fahrrad", "Fahrrad", "fahrrad rad"],
  ["freizeit", "Popcorn", "freizeit kino kultur hobby ausgehen unterhaltung"], ["sport", "Hantel und Ball", "sport fitness verein training"], ["spiele", "Controller", "spiele spiel gaming"], ["feier", "Torte", "feier geburtstag party fest"],
  ["medien", "Handy", "telefon handy medien internet streaming"], ["computer", "Laptop", "computer technik elektronik software"], ["strom", "Glühbirne", "strom gas energie heizung nebenkosten"], ["versicherung", "Regenschirm", "versicherung schutz"],
  ["gesundheit", "Herz", "gesundheit arzt"], ["medizin", "Medizin", "apotheke medizin medikamente"], ["pflege", "Seife und Kamm", "pflege drogerie friseur kosmetik"], ["kleidung", "Kleidung", "kleidung schuhe mode"],
  ["kinder", "Teddy", "kinder kind kita spielzeug"], ["baby", "Fläschchen", "baby"], ["bildung", "Bücher", "bildung schule studium kurs bücher"], ["haustier", "Napf", "haustier hund katze tier futter"],
  ["reisen", "Koffer", "reise reisen ausflug hotel"], ["strand", "Sonnenschirm", "urlaub ferien strand meer"], ["garten", "Pflanze", "garten pflanzen balkon blumen"], ["handwerk", "Werkzeugkiste", "handwerk werkzeug baumarkt reparatur"],
  ["geschenke", "Geschenk", "geschenke geschenk weihnachten"], ["spenden", "Hand mit Herz", "spenden spende hilfe"], ["einkommen", "Geldsack", "einkommen gehalt lohn"], ["sparen", "Sparschwein", "sparen rücklage vorsorge"],
  ["depot", "Balken mit Münze", "depot aktien fonds anlage"], ["karten", "Bankkarten", "karte karten kreditkarte bank kredit"], ["dokumente", "Urkunde", "steuer steuern gebühren amt vertrag dokumente"],
];

/** What can be picked: the pictures above and those of the subcategories. */
export const PICTURES = [...ARTS, ...[["tausch", "Pfeile", "tausch umbuchung"], ["kredit", "Kredit", "kredit kredite raten darlehen"]] as typeof ARTS, ...[...BASE, ...OPTIONAL, ...UNSPENT].flatMap((c) => c.subs.map(([name, art]): (typeof ARTS)[number] => [art, name, name.toLowerCase().split(/[^\p{L}]+/u).join(" ")]))]
  .filter(([art], i, all) => all.findIndex((p) => p[0] === art) === i);

export const fromEntry = ({ name, art, hue, subs, kind }: Entry): Category => ({ name, art, hue, kind, limit: null, words: "", subs: subs.map(([n, a]) => ({ name: n, art: a })) });
/** What somebody starts with who picked these on the way in. */
export const firstWith = (picked: string[]) => [...BASE.slice(0, -1), ...OPTIONAL.filter((o) => picked.includes(o.name)), ...BASE.slice(-1), ...UNSPENT].map(fromEntry);

/** How many months lie between two. */
export const between = (a: string, b: string) => (Number(b.slice(0, 4)) - Number(a.slice(0, 4))) * 12 + Number(b.slice(5, 7)) - Number(a.slice(5, 7));
/** A contract's share of one month, so quarterly and yearly ones add up with the rest. */
export const perMonth = (c: Contract) => c.amount / (c.every ?? 1);
export const priceIn = (c: Contract, month: string) => (c.before && month <= c.before.until ? c.before.amount : c.amount);
/** What these come to for the user, without the parts that others bear. */
export const total = (list: { amount: number; others?: number }[]) => Math.round(list.reduce((s, b) => s + b.amount + (b.others ?? 0), 0) * 100) / 100;
/** What these do to an account, whoever bears them. */
export const moved = (list: { amount: number }[]) => Math.round(list.reduce((s, b) => s + b.amount, 0) * 100) / 100;
