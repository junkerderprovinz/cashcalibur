// Writes the tables of the web interface to app/src/main/assets/words, so both
// say the same: node android/words.mjs. With --check it only tells whether the
// files are up to date. What only the app says is in app-de.json beside them.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { registerHooks } from "node:module";

const SRC = new URL("../web/src/", import.meta.url);
const OUT = new URL("./app/src/main/assets/words/", import.meta.url);

// The tables only need the English sentence, and not the page that shows it.
const STUB = "data:text/javascript,export const t = (s) => s; export const named = t; export const language = 'en';";
registerHooks({
  resolve: (name, context, next) => (name.endsWith("/i18n.ts") ? { url: STUB, format: "module", shortCircuit: true } : next(name, context)),
});
const from = (file) => import(new URL(file, SRC));

const { de } = await from("languages/de.ts");
const { NAMES } = await from("languages/names.ts");
const { PICTURES: ENGLISH } = await from("languages/pictures.ts");
const { BASE, OPTIONAL, UNSPENT } = await from("catalog.ts");
const { PICTURES } = await from("data.ts");
const { RESERVE } = await from("reserve-list.ts");

const files = {
  "de.json": de,
  "names.json": NAMES,
  "pictures.json": ENGLISH,
  "catalog.json": { base: BASE, optional: OPTIONAL, unspent: UNSPENT, pictures: PICTURES, reserve: RESERVE },
};
let old = 0;
for (const [name, table] of Object.entries(files)) {
  const file = new URL(name, OUT);
  const text = `${JSON.stringify(table, null, 1)}\n`;
  if (existsSync(file) && readFileSync(file, "utf8").replaceAll("\r\n", "\n") === text) continue;
  old++;
  if (process.argv.includes("--check")) console.error(`${name} is out of date, run node android/words.mjs`);
  else writeFileSync(file, text);
}
if (old && process.argv.includes("--check")) process.exit(1);
