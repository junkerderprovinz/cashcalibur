import { t } from "./i18n.ts";

/** `kind` is set where money does not count as spent: income, savings and moves between own accounts. */
export type Kind = "in" | "save" | "move";
export interface Entry { name: string; art: string; hue: number; subs: [name: string, art: string][]; kind?: Kind; ask?: string }

/** Everybody starts with these. */
export const BASE: Entry[] = [
  { name: "Wohnen", art: "wohnen", hue: 6, subs: [["Miete", "schluessel"], ["Nebenkosten", "l-nebenkosten"], ["Strom & Heizung", "strom"], ["Internet", "router"], ["Möbel & Haushalt", "sofa"], ["Haushaltsgeräte", "waschmaschine"], ["Reparaturen", "handwerk"], ["Baumarkt", "baumarkt"], ["Garten", "garten"]] },
  { name: "Lebensmittel", art: "lebensmittel", hue: 3, subs: [["Supermarkt", "einkaufswagen"], ["Bäcker", "brot"], ["Getränke", "getraenke"], ["Tabak", "z-zigarette"]] },
  { name: "Gastronomie", art: "restaurant", hue: 1, subs: [["Restaurant", "teller"], ["Café", "cafe"], ["Lieferdienst", "pizza"], ["Mittagspause", "brotdose"], ["Bar & Kneipe", "e-cocktail"]] },
  { name: "Mobilität", art: "unterwegs", hue: 5, subs: [["Tankstelle & Ladesäule", "tanken"], ["Werkstatt & HU", "f-hebebuehne"], ["Reifen & Ersatzteile", "reifen"], ["Kfz-Versicherung & Steuer", "dokumente"], ["Parken & Maut", "parkuhr"], ["Bus & Bahn", "bahn"], ["Fahrrad", "fahrrad"], ["Taxi & Mietwagen", "taxi"]] },
  { name: "Telefon & Medien", art: "medien", hue: 4, subs: [["Handy", "sim"], ["Streaming", "fernseher"], ["Musik & Hörbücher", "c-musikabo"], ["Zeitungen", "b-zeitung"], ["Apps & Software", "computer"], ["Rundfunkbeitrag", "radio"]] },
  { name: "Freizeit & Reisen", art: "freizeit", hue: 2, subs: [["Hotels & Unterkünfte", "bett"], ["Anreise", "flugzeug"], ["Ausflüge", "strand"], ["Kino", "klappe"], ["Konzerte", "h-ticket"], ["Kultur", "h-theatermaske"], ["Feste & Feiern", "feier"], ["Sport", "sport"], ["Spiele", "spiele"], ["Hobby", "palette"], ["Vereine & Mitgliedschaften", "s-pokal"], ["Lotto & Glücksspiel", "z-lotto"]] },
  { name: "Einkäufe", art: "kleidung", hue: 7, subs: [["Kleidung", "jeans"], ["Schuhe", "schuhe"], ["Schmuck & Uhren", "schmuck"], ["Technik", "kopfhoerer"], ["Bücher", "buch"], ["Onlineshops", "paket"], ["Post & Versand", "b-posttasche"]] },
  { name: "Gesundheit & Pflege", art: "gesundheit", hue: 0, subs: [["Arzt", "stethoskop"], ["Zahnarzt", "zahnarzt"], ["Apotheke", "medizin"], ["Brille & Hörgerät", "brille"], ["Therapie", "m-psyche"], ["Massage", "massage"], ["Drogerie", "pflege"], ["Kosmetik", "kosmetik"], ["Friseur", "schere"]] },
  { name: "Versicherungen", art: "versicherung", hue: 5, subs: [["Haftpflicht", "schild"], ["Hausrat & Gebäude", "sessel"], ["Krankenversicherung", "kassenkarte"], ["Zahnzusatz", "zahnschutz"], ["Berufsunfähigkeit", "kruecken"], ["Unfall", "unfall"], ["Rechtsschutz", "waage"], ["Leben", "rettungsring"], ["Reise", "reiseschutz"]] },
  { name: "Geschenke", art: "geschenke", hue: 0, subs: [["Geschenke", "tuete"], ["Spenden", "spenden"]] },
  { name: "Steuern & Gebühren", art: "dokumente", hue: 2, subs: [["Steuern", "rechner"], ["Gebühren", "rathaus"], ["Strafzettel & Bußgelder", "strafzettel"], ["Bankgebühren", "z-bank"], ["Beratung & Recht", "b-paragraf"]] },
  { name: "Sonstiges", art: "z-regenbogen", hue: 4, subs: [] },
];
/** Offered on the first start and later in the settings. */
export const OPTIONAL: Entry[] = [
  { name: "Kredite", art: "kredit", hue: 6, ask: t("House, car or instalments"), subs: [["Immobilie", "hauskredit"], ["Auto & Leasing", "autoschluessel"], ["Ratenkauf", "ratenkauf"], ["Privatkredit", "geldsack"]] },
  { name: "Kinder", art: "kinder", hue: 1, ask: t("Childcare, clothes, pocket money"), subs: [["Betreuung", "baukloetze"], ["Windeln & Babynahrung", "baby"], ["Kinderkleidung", "kinderkleidung"], ["Spielzeug", "holzzug"], ["Taschengeld", "boerse"], ["Sport & Vereine", "s-fussball"], ["Unterhalt", "p-unterhalt"]] },
  { name: "Bildung", art: "bildung", hue: 4, ask: t("School, university or courses"), subs: [["Schule", "rucksack"], ["Studium", "diplom"], ["Kurse & Fortbildungen", "tafel"], ["Lernmaterial", "lernmaterial"]] },
  { name: "Haustier", art: "haustier", hue: 3, ask: t("Food and vet"), subs: [["Futter", "futter"], ["Tierarzt", "tierarzt"], ["Zubehör", "leine"], ["Tierversicherung", "v-hund"]] },
  { name: "Selbstständig", art: "b-aktentasche", hue: 5, ask: t("Working for yourself"), subs: [["Büro", "b-schreibtisch"], ["Material", "n-material"], ["Werbung", "z-megafon"], ["Reisekosten", "reisen"], ["Weiterbildung", "j-onlinekurs"]] },
];
export const INCOME = "Einkommen";
export const TRANSFER = "Umbuchung";
export const CASH = "Bargeldabhebung";
export const UNSPENT: Entry[] = [
  { name: INCOME, art: "einkommen", hue: 3, kind: "in", subs: [["Gehalt", "scheine"], ["Nebenverdienst", "geldbeutel"], ["Kindergeld", "kinderwagen"], ["Steuererstattung", "beleg"], ["Zinsen & Dividenden", "muenzpflanze"], ["Rente", "a-rente"], ["Arbeitslosengeld & Elterngeld", "o-arbeitsamt"], ["Mieteinnahmen", "a-mietshaus"], ["Unterhalt", "p-unterhalt"], ["Verkäufe", "n-flohmarkt"], ["Rückzahlungen", "z-muenzstapel"]] },
  { name: "Ersparnisse & Anlagen", art: "sparen", hue: 7, kind: "save", subs: [["Rücklagen", "tresor"], ["ETF-Sparplan", "etf"], ["Aktien", "depot"], ["Krypto", "krypto"], ["Altersvorsorge", "sanduhr"], ["Bausparen", "a-bausparen"]] },
  { name: TRANSFER, art: "tausch", hue: 5, kind: "move", subs: [[CASH, "z-geldautomat"]] },
];
