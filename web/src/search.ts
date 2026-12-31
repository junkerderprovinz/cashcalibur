import type { Category } from "./data.ts";
import { hasAmount } from "./format.ts";
import { isRunning } from "./guarantee.ts";
import { named, t } from "./i18n.ts";
import { state } from "./state.ts";
import { mentions } from "./store.ts";
import { bothNames } from "./stored-names.ts";

/** Something to switch or start in the settings. `card` is the heading it stands under, `words` is what else people call it. */
export interface Setting { name: string; page: string; card?: string; words?: string; when?: () => boolean }
const owner = () => state.person.owner;
const asks = () => owner() && state.ki.on;
const SETTINGS: Setting[] = [
  { name: t("Language"), page: "allgemein", card: t("Language") },
  { name: t("Notifications"), page: "allgemein", card: t("Notifications"), words: t("notice alert push reminder") },
  { name: t("Automatic backup"), page: "allgemein", card: t("Automatic backups"), words: t("back up save copy"), when: () => !!state.backups },
  { name: t("Export or import a backup"), page: "allgemein", card: t("Automatic backups"), words: t("restore recover"), when: () => !!state.backups },
  { name: t("Save as a spreadsheet"), page: "allgemein", card: t("Automatic backups"), words: t("excel csv export table"), when: () => !!state.backups },
  { name: t("Light or dark"), page: "aussehen", card: t("Appearance"), words: t("brightness design theme mode night oled black") },
  { name: t("Hide amounts"), page: "aussehen", card: t("Appearance"), words: t("conceal privacy shake") },
  { name: t("Colours"), page: "aussehen", card: t("Appearance"), words: t("accent color palette tone colourful") },
  { name: t("Corners, light and icons"), page: "aussehen", card: t("Appearance"), words: t("layout row height labels buttons") },
  { name: t("Animations"), page: "aussehen", card: t("Appearance"), words: t("motion movement") },
  { name: t("Cards on the overview"), page: "aussehen", card: t("Arrangement"), words: t("arrange order sort") },
  { name: t("Add an account"), page: "banken", words: t("connect bank crypto exchange wallet link investment") },
  { name: t("Edit categories"), page: "kategorien", words: t("subcategory create delete") },
  { name: t("Categorise transactions automatically"), page: "regeln", words: t("rule sort") },
  { name: t("Connect an AI"), page: "ki", words: t("assistant artificial intelligence"), when: owner },
  { name: t("What the AI does"), page: "ki", card: t("What it does"), words: t("assistant read receipt dictate ask question"), when: asks },
  { name: t("Invite someone"), page: "personen", words: t("share family flatmate partner"), when: owner },
  { name: t("Name and picture"), page: "personen", words: t("profile photo avatar character"), when: () => state.people.length > 1 },
  { name: t("Widget for the home screen"), page: "widget" },
  { name: t("Password"), page: "sperre", card: t("Sign-in"), words: t("change password lock login") },
  { name: t("Two-factor authentication"), page: "sperre", card: t("Sign-in"), words: t("2fa code authenticator") },
  { name: t("Passkeys and fingerprint"), page: "sperre", card: t("Sign-in"), words: t("face id touch password sign in login biometric") },
  { name: t("Signed-in devices"), page: "sperre", card: t("Sessions"), words: t("sessions sign out log out"), when: () => state.locked },
  { name: t("Encryption"), page: "sperre", card: t("Encryption"), words: t("key recovery codes"), when: owner },
  { name: t("Move from another app"), page: "daten", card: t("Moving in"), words: t("import finanzguru wallet ynab") },
  { name: t("Import a bank statement"), page: "daten", card: t("Transactions"), words: t("import csv file camt mt940 qif ofx") },
  { name: t("For your tax return"), page: "daten", card: t("Transactions"), words: t("tax office receipts export") },
  { name: t("Version and updates"), page: "info", words: t("news upgrade release") },
  { name: t("Help and error reports"), page: "info", card: t("Help"), words: t("github support problem log bug") },
];

/** How well a name fits: it begins with the word, a later part of it does, it holds the word, or only something beside the name fits. */
const fit = (name: string, word: string) => {
  const at = name.toLowerCase().indexOf(word);
  return at < 0 ? 3 : at === 0 ? 0 : /[\s\-(&/]/.test(name[at - 1]) ? 1 : 2;
};
const best = <T extends { name: string }>(list: T[], word: string) => list.toSorted((a, b) => fit(a.name, word) - fit(b.name, word));
const has = (word: string, ...texts: (string | null | undefined)[]) => texts.some((t) => t?.toLowerCase().includes(word));

export const settingsFor = (word: string) => best(SETTINGS.filter((s) => (s.when?.() ?? true) && has(word, s.name, s.words)), word);

const partsOf = (c: Category, word: string) => [...(has(word, ...bothNames(c.name)) ? [{ c, sub: undefined, name: named(c.name) }] : []), ...c.subs.filter((s) => has(word, ...bothNames(s.name))).map((s) => ({ c, sub: s.name, name: named(s.name) }))];
const NOTHING = { accounts: [], contracts: [], loans: [], goals: [], projects: [], categories: [], settings: [], receipts: [], bookings: [] };

/** Everything the word fits. What it says about bookings holds for their list as well, where the same word shows the same ones. */
export function found(typed: string) {
  const word = typed.trim().toLowerCase();
  if (!word) return NOTHING;
  const hits = best(state.accounts.filter((a) => has(word, ...bothNames(a.name), a.bank)), word);
  return {
    accounts: hits.toSorted((a, b) => Number(!!a.archived) - Number(!!b.archived)),
    contracts: best(state.contracts.filter((c) => !state.loans.some((l) => l.name === c.name) && (has(word, c.name, ...bothNames(c.category), ...bothNames(c.sub)) || hasAmount(word, c.amount))), word),
    loans: best(state.loans.filter((l) => has(word, l.name) || hasAmount(word, l.pay)), word),
    goals: best(state.goals.filter((g) => has(word, g.name)), word),
    projects: best(state.projects.filter((p) => has(word, p.name)), word),
    categories: best(state.categories.flatMap((c) => partsOf(c, word)), word),
    settings: settingsFor(word),
    receipts: has(word, t("warranty"), t("guarantee")) ? state.bookings.filter(isRunning) : [],
    bookings: state.bookings.filter((b) => mentions(b, word)),
  };
}

const KEPT = 5;
export function withLatest(words: string[], typed: string) {
  const word = typed.trim();
  return word ? [word, ...words.filter((w) => w.toLowerCase() !== word.toLowerCase())].slice(0, KEPT) : words;
}
