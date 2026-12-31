// Writes the marks of banks, coins and services for the app: node android/marks.mjs.
// Every drawing becomes a file GlimMark can read, and looks.json says which bank
// has which. It needs the packages of the web interface (npm ci in web/). With
// --check it only tells whether the files are up to date.
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { registerHooks, stripTypeScriptTypes } from "node:module";

const SRC = new URL("../web/src/", import.meta.url);
const ASSETS = new URL("./app/src/main/assets/", import.meta.url);
const STUB = "data:text/javascript,export const t = (s) => s; export const named = t; export const language = 'en';";
registerHooks({
  resolve: (name, context, next) => (name.endsWith("/i18n.ts") ? { url: STUB, format: "module", shortCircuit: true } : next(name, context)),
});
const from = (file) => import(new URL(file, SRC));

const { BANK_MARKS } = await from("bank-marks.ts");
const { EXCHANGE_MARKS } = await from("exchange-marks.ts");
const { APP_MARKS } = await from("app-marks.ts");
const { AI_MARKS } = await from("ai-marks.ts");
const { WAY_MARKS } = await from("way-marks.ts");
const { MARKS } = await from("marks.ts");
const { GROUNDS } = await from("account-grounds.ts");
const core = (file) => import(new URL(`../web/node_modules/@glimstone/core/dist/${file}.js`, import.meta.url));
const { CRYPTO_MARKS } = await core("cryptoMarks");
const { MCP_MARKS } = await core("mcpMarks");

const drawings = {};
const tiles = {};
// The renderer knows no currentColor, so what takes the colour of the words asks for the ink like the rest.
const settled = (svg) => svg.replaceAll(/var\(--mark-ink,currentColor\)|currentColor/g, "var(--mark-ink,light-dark(#161616,#ffffff))");
function mark(name, { svg, hover, tile, ink, wordmark }) {
  drawings[name] = settled(svg);
  if (hover) drawings[`${name}-lit`] = settled(hover);
  tiles[name] = { tile, ink, ...(hover && { lit: true }), ...(wordmark && { word: true }) };
}
const all = (group, marks) => Object.entries(marks).forEach(([id, m]) => mark(`${group}-${id}`, m));

all("app", APP_MARKS);
all("way", WAY_MARKS);
all("coin", CRYPTO_MARKS);
all("ki", { ...AI_MARKS, ...MARKS, grok: MCP_MARKS.grok, perplexity: MCP_MARKS.perplexity, qwen: MCP_MARKS.qwen });
all("exchange", { ...EXCHANGE_MARKS, coinbase: { tile: "#0052FF", ink: "#FFFFFF", svg: BANK_MARKS.coinbase } });

// The tables about banks stand between components, so they are cut out of the page's source.
const page = readFileSync(new URL("bank-tile.tsx", SRC), "utf8");
const coins = readFileSync(new URL("coins.tsx", SRC), "utf8");
function table(source, name, open, close) {
  const at = source.indexOf(`const ${name}`);
  const start = source.indexOf(open, source.indexOf(" = ", at));
  const end = source.indexOf(`\n${close};`, start);
  if (at < 0 || start < 0 || end < 0) throw new Error(`no ${name}`);
  return stripTypeScriptTypes(`(${source.slice(start, end + 1 + close.length)})`);
}
const exchanges = [...coins.matchAll(/\{ id: "(\w+)", name: "([^"]+)"/g)].map(([, id, name]) => ({ id, name }));
const run = (code, names) => new Function(...Object.keys(names), `return ${code}`)(...Object.values(names));
const looks = run(table(page, "LOOKS", "{", "}"), {
  M: new Proxy({}, { get: (_, key) => `bank-${key}` }),
  C: new Proxy({}, { get: (_, key) => ({ svg: `coin-${key}` }) }),
  EXCHANGES: exchanges,
  exchangeMark: (name) => { const id = `exchange-${exchanges.find((e) => e.name === name).id}`; return { ...tiles[id], svg: id }; },
});
for (const look of Object.values(looks)) {
  for (const name of [look.mark, look.word]) {
    if (name?.startsWith("bank-")) mark(name, { svg: BANK_MARKS[name.slice(5)], tile: look.ground, ink: look.ink });
  }
}
const names = run(table(page, "NAMES", "[", "]"), {}).map(([shape, name]) => [shape.source, name]);
const { RESERVE } = await from("reserve-list.ts");
const cards = RESERVE.find(([group]) => group === "Zahlungskarten")[1].map(([art, name, words]) => [art, `${name.toLowerCase()} ${words}`]);
const arts = run(table(page, "ACCOUNT_ARTS", "[", "]"), { CARD_ARTS: cards });

const check = process.argv.includes("--check");
let old = 0;
function write(folder, name, text) {
  const file = new URL(name, folder);
  if (existsSync(file) && readFileSync(file, "utf8").replaceAll("\r\n", "\n") === text) return;
  old++;
  if (check) console.error(`${name} is out of date, run node android/marks.mjs`);
  else writeFileSync(file, text);
}
const folder = new URL("glimstone/marks/", ASSETS);
mkdirSync(folder, { recursive: true });
for (const [name, svg] of Object.entries(drawings)) write(folder, `${name}.svg`, `${svg}\n`);
for (const file of readdirSync(folder)) {
  if (file.slice(0, -4) in drawings) continue;
  old++;
  if (check) console.error(`${file} has no source any more, run node android/marks.mjs`);
  else rmSync(new URL(file, folder));
}
write(new URL("words/", ASSETS), "looks.json", `${JSON.stringify({ marks: tiles, banks: looks, names, grounds: GROUNDS, arts, exchanges }, null, 1)}\n`);
if (old && check) process.exit(1);
