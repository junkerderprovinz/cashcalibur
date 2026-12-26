import type { Category } from "./data.ts";
import { hasAmount } from "./format.ts";
import { isRunning } from "./guarantee.ts";
import { state } from "./state.ts";
import { mentions } from "./store.ts";

/** Something to switch or start in the settings. `card` is the heading it stands under, `words` is what else people call it. */
export interface Setting { name: string; page: string; card?: string; words?: string; when?: () => boolean }
const owner = () => state.person.owner;
const asks = () => owner() && state.ki.on;
const SETTINGS: Setting[] = [
  { name: "Sprache", page: "allgemein", card: "Sprache" },
  { name: "Mitteilungen", page: "allgemein", card: "Mitteilungen", words: "benachrichtigung hinweis push erinnerung" },
  { name: "Automatische Sicherung", page: "allgemein", card: "Automatische Sicherungen", words: "backup sichern", when: () => !!state.backups },
  { name: "Sicherung exportieren oder importieren", page: "allgemein", card: "Automatische Sicherungen", words: "backup wiederherstellen", when: () => !!state.backups },
  { name: "Als Tabelle speichern", page: "allgemein", card: "Automatische Sicherungen", words: "excel csv export", when: () => !!state.backups },
  { name: "Für die Steuer", page: "allgemein", card: "Automatische Sicherungen", words: "steuererklärung finanzamt belege export", when: () => !!state.backups },
  { name: "Hell oder dunkel", page: "aussehen", card: "Darstellung", words: "helligkeit design modus nacht oled schwarz" },
  { name: "Beträge verbergen", page: "aussehen", card: "Darstellung", words: "ausblenden verstecken schütteln" },
  { name: "Farben", page: "aussehen", card: "Darstellung", words: "akzentfarbe palette grundton bunt" },
  { name: "Ecken, Licht und Symbole", page: "aussehen", card: "Darstellung", words: "layout zeilenhöhe beschriftung knöpfe" },
  { name: "Animationen", page: "aussehen", card: "Darstellung", words: "bewegung" },
  { name: "Karten der Übersicht", page: "aussehen", card: "Anordnung", words: "anordnen sortieren" },
  { name: "Konto hinzufügen", page: "banken", words: "bank verbinden krypto börse wallet anbinden depot" },
  { name: "Kategorien bearbeiten", page: "kategorien", words: "unterkategorie anlegen löschen" },
  { name: "Buchungen automatisch zuordnen", page: "regeln", words: "regel" },
  { name: "KI verbinden", page: "ki", words: "assistent künstliche intelligenz", when: owner },
  { name: "Was die KI macht", page: "ki", card: "Was sie macht", words: "assistent kassenzettel lesen diktieren fragen", when: asks },
  { name: "Jemanden einladen", page: "personen", words: "teilen familie wg partner", when: owner },
  { name: "Name und Bild", page: "personen", words: "profilbild foto figur", when: () => state.people.length > 1 },
  { name: "Widget für den Startbildschirm", page: "widget" },
  { name: "Passwort", page: "sperre", card: "Anmeldung", words: "kennwort ändern sperre" },
  { name: "Zwei-Faktor-Authentifizierung", page: "sperre", card: "Anmeldung", words: "2fa code authenticator" },
  { name: "Passkeys und Fingerabdruck", page: "sperre", card: "Anmeldung", words: "gesicht face id touch passwort anmelden" },
  { name: "Angemeldete Geräte", page: "sperre", card: "Sitzungen", words: "sitzungen abmelden", when: () => state.locked },
  { name: "Verschlüsselung", page: "sperre", card: "Verschlüsselung", words: "schlüssel wiederherstellungscodes", when: owner },
  { name: "Aus einer anderen App umziehen", page: "daten", card: "Umziehen", words: "import finanzguru wallet ynab" },
  { name: "Kontoauszug einlesen", page: "daten", card: "Buchungen", words: "import csv datei camt mt940 qif ofx" },
  { name: "Für die Steuer", page: "daten", card: "Buchungen", words: "steuererklärung finanzamt belege export", when: () => !owner() },
  { name: "Version und Update", page: "info", words: "neuigkeiten aktualisieren" },
  { name: "Hilfe und Fehlerbericht", page: "info", card: "Hilfe", words: "github support problem protokoll" },
];

/** How well a name fits: it begins with the word, a later part of it does, it holds the word, or only something beside the name fits. */
const fit = (name: string, word: string) => {
  const at = name.toLowerCase().indexOf(word);
  return at < 0 ? 3 : at === 0 ? 0 : /[\s\-(&/]/.test(name[at - 1]) ? 1 : 2;
};
const best = <T extends { name: string }>(list: T[], word: string) => list.toSorted((a, b) => fit(a.name, word) - fit(b.name, word));
const has = (word: string, ...texts: (string | null | undefined)[]) => texts.some((t) => t?.toLowerCase().includes(word));

export const settingsFor = (word: string) => best(SETTINGS.filter((s) => (s.when?.() ?? true) && has(word, s.name, s.words)), word);

const partsOf = (c: Category, word: string) => [...(has(word, c.name) ? [{ c, sub: undefined, name: c.name }] : []), ...c.subs.filter((s) => has(word, s.name)).map((s) => ({ c, sub: s.name, name: s.name }))];
const NOTHING = { accounts: [], contracts: [], loans: [], goals: [], projects: [], categories: [], settings: [], receipts: [], bookings: [] };

/** Everything the word fits. What it says about bookings holds for their list as well, where the same word shows the same ones. */
export function found(typed: string) {
  const word = typed.trim().toLowerCase();
  if (!word) return NOTHING;
  const hits = best(state.accounts.filter((a) => has(word, a.name, a.bank)), word);
  return {
    accounts: hits.toSorted((a, b) => Number(!!a.archived) - Number(!!b.archived)),
    contracts: best(state.contracts.filter((c) => !state.loans.some((l) => l.name === c.name) && (has(word, c.name, c.category, c.sub) || hasAmount(word, c.amount))), word),
    loans: best(state.loans.filter((l) => has(word, l.name) || hasAmount(word, l.pay)), word),
    goals: best(state.goals.filter((g) => has(word, g.name)), word),
    projects: best(state.projects.filter((p) => has(word, p.name)), word),
    categories: best(state.categories.flatMap((c) => partsOf(c, word)), word),
    settings: settingsFor(word),
    receipts: has(word, "garantie", "gewährleistung") ? state.bookings.filter(isRunning) : [],
    bookings: state.bookings.filter((b) => mentions(b, word)),
  };
}

const KEPT = 5;
export function withLatest(words: string[], typed: string) {
  const word = typed.trim();
  return word ? [word, ...words.filter((w) => w.toLowerCase() !== word.toLowerCase())].slice(0, KEPT) : words;
}
