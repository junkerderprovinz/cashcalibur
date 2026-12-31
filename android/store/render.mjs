// Builds the pictures of the store listing and the phones of the README from
// screenshots of the app.
//
// They are read from the folder named first, as <locale>-<page>.png with the
// pages of PAGES and as readme-<page>.png, and the pictures land in the folder
// named second, under the paths the repository uses.
//
// Captions are set in the house typeface, read as TTF from HOUSE_FONTS
// (default %LOCALAPPDATA%\halleluja-fonts).
//
// Needs uv, and playwright-core installed globally with its Firefox.
// Run: node android/store/render.mjs <screenshots> <out>
import { execFileSync, execSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const [shots, out] = process.argv.slice(2);
if (!out) throw new Error("name the folder with the screenshots and the one for the pictures");

// In the order of the listing.
const PAGES = ["overview", "transactions", "contracts", "insights"];

const TEXTS = {
  "de-DE": {
    sub: "Dein Geld auf einen Blick, vom eigenen Server",
    tagline: "Dein Geld auf einen Blick,<br>vom eigenen Server.",
    overview: "Was ist <em>bis zum Gehalt</em> noch frei?",
    transactions: "Alle Konten und Buchungen <em>an einem Ort</em>",
    contracts: "Deine Verträge, <em>von selbst gefunden</em>",
    insights: "Sieh dir an, <em>wofür dein Geld weggeht</em>",
  },
  "en-US": {
    sub: "Your money at a glance, from your own server",
    tagline: "Your money at a glance,<br>from your own server.",
    overview: "What's still yours <em>until payday?</em>",
    transactions: "All accounts and transactions <em>in one place</em>",
    contracts: "Your contracts, <em>found for you</em>",
    insights: "See <em>where your money goes</em>",
  },
};

const dataUrl = (buf, type) => `data:${type};base64,${buf.toString("base64")}`;
const mark = dataUrl(readFileSync(join(root, "web/src/logo.svg")), "image/svg+xml");
const font = (file) => dataUrl(readFileSync(join(process.env.HOUSE_FONTS ?? join(process.env.LOCALAPPDATA ?? tmpdir(), "halleluja-fonts"), file)), "font/ttf");

const css = `
@font-face { font-family: "Bree Serif"; src: url(${font("bree-serif-regular.ttf")}); }
@font-face { font-family: Bree; src: url(${font("bree-light.ttf")}); font-weight: 300; }
* { box-sizing: border-box; margin: 0; }
html, body { height: 100%; }
body { position: relative; overflow: hidden; font: 300 16px Bree, sans-serif; background: radial-gradient(55% 60% at 62% 35%, #26231d, #0f0e0c 72%); }
body::after { content: ""; position: absolute; inset: 0; box-shadow: inset 0 0 200px rgba(0, 0, 0, .6); }
.relief { position: absolute; transform: rotate(-10deg); opacity: .2;
  filter: grayscale(1) brightness(.36) contrast(1.2) drop-shadow(-2px -2px 0 rgba(255, 255, 255, .16)) drop-shadow(12px 18px 26px rgba(0, 0, 0, .85)); }
h1 { font-family: "Bree Serif", serif; font-weight: 400; color: #f4f4f4; text-wrap: balance; }
h1 em { font-style: normal; color: #FCC419; }
.copy { position: absolute; z-index: 1; display: flex; flex-direction: column; }
.sub { color: #9d9481; line-height: 1.35; }
.phones { position: absolute; z-index: 1; transform: translateX(-50%); filter: drop-shadow(0 18px 30px rgba(0, 0, 0, .5)); }
`;

const page = (body, more = "") => `<!doctype html><html><head><meta charset="utf-8"><style>${css}${more}</style></head><body>${body}</body></html>`;

/** Draws the pages of one locale on phones beside each other. */
const frame = (locale, pages, file, ...options) => execFileSync("uv", [
  "run", "--no-project", "--python", "3.13", "--with", "bpy", "--with", "pillow",
  "--extra-index-url", "https://download.blender.org/pypi/",
  "python", join(root, "scripts/frame_screenshots.py"), ...options,
  "phones", ...pages.map((name) => join(shots, `${locale}-${name}.png`)), file,
]);

/** Phones as an image `h` tall, centred on `x`. */
function phones(locale, pages, { x, y, h }) {
  const folder = mkdtempSync(join(tmpdir(), "phones-"));
  try {
    const file = join(folder, "phones.png");
    frame(locale, pages, file, "--width", "3360");
    return `<img class="phones" src="${dataUrl(readFileSync(file), "image/png")}" style="left:${x}px;top:${y}px;height:${h}px">`;
  } finally {
    rmSync(folder, { recursive: true });
  }
}

const relief = (style) => `<img class="relief" src="${mark}" style="${style}">`;

const listing = (phone, caption, sub) => page(
  `${relief("width:78%;left:-16%;top:-5%")}<div class="copy"><h1>${caption}</h1><p class="sub">${sub}</p></div>${phone}`,
  ".copy { left: 88px; right: 88px; top: 84px; gap: 24px; } h1 { font-size: 78px; line-height: 1.12; } .sub { font-size: 34px; }",
);

const feature = (pair, tagline) => page(
  `${relief("width:46%;left:-9%;top:-4%")}<div class="copy"><img src="${mark}"><h1>CashCalibur</h1><p class="sub">${tagline}</p></div>${pair}`,
  ".copy { left: 62px; top: 0; bottom: 0; justify-content: center; gap: 18px; } .copy img { width: 92px; } h1 { font-size: 62px; line-height: 1; } .sub { font-size: 25px; }",
);

// Play rounds the corners itself.
const icon = page(`<img src="${mark}" style="position:absolute;inset:46px;width:420px;height:420px">`, "body { background: #121212; } body::after { display: none; }");

const { firefox } = createRequire(import.meta.url)(`${execSync("npm root -g").toString().trim()}/playwright-core`);
const browser = await firefox.launch();

async function render(html, width, height, path) {
  const tab = await browser.newPage({ viewport: { width, height } });
  await tab.setContent(html);
  await tab.evaluate(() => Promise.all([document.fonts.ready, ...[...document.images].map((img) => img.decode())]));
  const file = join(out, path);
  mkdirSync(dirname(file), { recursive: true });
  await tab.screenshot({ path: file });
  await tab.close();
  console.log(`wrote ${file}`);
}

try {
  for (const [locale, text] of Object.entries(TEXTS)) {
    const images = `fastlane/metadata/android/${locale}/images`;
    for (const [i, name] of PAGES.entries()) {
      await render(listing(phones(locale, [name], { x: 540, y: 388, h: 1476 }), text[name], text.sub), 1080, 1920, `${images}/phoneScreenshots/${i + 1}.png`);
    }
    await render(feature(phones(locale, ["insights", "overview"], { x: 780, y: 34, h: 432 }), text.tagline), 1024, 500, `${images}/featureGraphic.png`);
    await render(icon, 512, 512, `${images}/icon.png`);
  }
} finally {
  await browser.close();
}

const readme = join(out, ".github/assets/screenshots");
mkdirSync(readme, { recursive: true });
const row = ["transactions", "overview", "insights"];
frame("readme", row, join(readme, "cashcalibur-phones.png"));
frame("readme", row, join(readme, "cashcalibur-phones-light.png"), "--light");
console.log(`wrote ${readme}`);
