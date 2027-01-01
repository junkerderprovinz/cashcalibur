// Builds the README screenshots in .github/assets/screenshots: pages of the demo,
// set into a tilted browser window by frame_screenshots.py, once in a dark frame
// and once in a light one for GitHub's light page. The phones come from
// android/store/render.mjs.
//
// Start the demo with DEMO_LANGUAGE=en and the web client in front of it, then
// run: node scripts/readme_screenshots.mjs http://localhost:5173
// Needs uv, and playwright-core installed globally with its Firefox.
import { execFileSync, execSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const { firefox } = createRequire(import.meta.url)(`${execSync("npm root -g").toString().trim()}/playwright-core`);
const root = dirname(dirname(fileURLToPath(import.meta.url)));
const out = join(root, ".github", "assets", "screenshots");
const [url, ...only] = process.argv.slice(2);
if (!url) throw new Error("name the address of the demo");

const WINDOW = { width: 1080, height: 720 };

// Each picture wears another of the accent presets.
const SHOTS = [
  { file: "overview", accent: "#FCC419", page: "uebersicht" },
  { file: "transactions", accent: "#1D99F3", page: "buchungen" },
  { file: "contracts", accent: "#6FDC8C", page: "vertraege" },
  { file: "insights", accent: "#BE95FF", page: "auswertung" },
  { file: "goals", accent: "#FF832B", page: "ziele" },
  { file: "shared-pot", accent: "#FF7EB6", page: "kasse" },
];

const FRAME = ["run", "--no-project", "--python", "3.13", "--with", "bpy", "--with", "pillow", "--extra-index-url", "https://download.blender.org/pypi/", "python", join(root, "scripts", "frame_screenshots.py")];

const folder = mkdtempSync(join(tmpdir(), "cashcalibur-readme-"));
const browser = await firefox.launch();
try {
  for (const { file, accent, page } of SHOTS.filter((s) => !only.length || only.includes(s.file))) {
    const context = await browser.newContext({ viewport: WINDOW, deviceScaleFactor: 3, colorScheme: "dark", locale: "en-GB" });
    await context.addInitScript((look) => localStorage.setItem("cashcalibur-look", look), JSON.stringify({ accent, motion: "off" }));
    const tab = await context.newPage();
    await tab.goto(`${url}/#/${page}`);
    await tab.locator("main").waitFor();
    await tab.evaluate(() => document.fonts.ready);
    await tab.waitForTimeout(1500);
    const shot = join(folder, `${file}.png`);
    await tab.screenshot({ path: shot });
    await context.close();
    for (const light of [false, true]) execFileSync("uv", [...FRAME, ...(light ? ["--light"] : []), "window", shot, join(out, `cashcalibur-${file}${light ? "-light" : ""}.png`)]);
    console.log(`wrote ${file}`);
  }
} finally {
  await browser.close();
  rmSync(folder, { recursive: true });
}
