// Renders packaging/macos/dmg-background.png (660 x 420, the DMG window set in
// tauri.conf.json) from an HTML page, with the name and accent of brand.json.
// Uses a Chromium browser in headless mode: Edge or Chrome, or CHROME_PATH.
//   node scripts/dmg-background.mjs
// Finder places the app icon at (180, 215) and the Applications link at
// (480, 215); the artwork leaves those spots free and points from one to the other.
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const brand = JSON.parse(readFileSync(join(root, "brand.json"), "utf8"));
const out = join(root, "packaging", "macos", "dmg-background.png");

const candidates = [
  process.env.CHROME_PATH,
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
].filter(Boolean);
const browser = candidates.find((p) => existsSync(p));
if (!browser) {
  console.error("No Chromium browser found; set CHROME_PATH.");
  process.exit(1);
}

const esc = (s) => s.replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const page = `<!doctype html>
<html><head><meta charset="utf-8"><style>
  html, body { margin: 0; width: 660px; height: 420px; overflow: hidden; }
  body {
    position: relative;
    font-family: -apple-system, "SF Pro Display", "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif;
    color: #e9ecf1;
    background:
      radial-gradient(420px 260px at 50% 52%, color-mix(in srgb, ${brand.accent} 14%, transparent), transparent 70%),
      linear-gradient(180deg, #161a20, #0d1014);
  }
  .grid {
    position: absolute; inset: 0;
    background-image: radial-gradient(rgba(255,255,255,0.06) 1px, transparent 1px);
    background-size: 22px 22px;
    mask-image: radial-gradient(closest-side, #000 40%, transparent);
  }
  h1 { position: absolute; top: 40px; width: 100%; margin: 0; text-align: center; font-size: 25px; font-weight: 700; letter-spacing: -0.01em; }
  p { position: absolute; top: 76px; width: 100%; margin: 0; text-align: center; font-size: 13px; color: #8b94a1; }
  /* Soft wells under the two icons. */
  .well { position: absolute; top: 135px; width: 152px; height: 178px; border-radius: 30px;
    background: rgba(255,255,255,0.035); border: 1px solid rgba(255,255,255,0.06); }
  .a { left: 104px; } .b { left: 404px; }
  svg { position: absolute; left: 0; top: 0; }
  .foot { position: absolute; bottom: 22px; width: 100%; text-align: center; font-size: 11px; color: #5d6672; }
</style></head><body>
  <div class="grid"></div>
  <h1>${esc(brand.name)}</h1>
  <p>Drag to Applications to install · Glissez dans Applications pour installer</p>
  <div class="well a"></div><div class="well b"></div>
  <svg width="660" height="420" viewBox="0 0 660 420">
    <defs>
      <linearGradient id="g" x1="0" x2="1"><stop offset="0" stop-color="${brand.accent}" stop-opacity="0.25"/><stop offset="1" stop-color="${brand.accent}"/></linearGradient>
    </defs>
    <path d="M272 212 C 310 186, 352 186, 386 208" fill="none" stroke="url(#g)" stroke-width="5" stroke-linecap="round" stroke-dasharray="2 12"/>
    <path d="M371 197 L 391 211 L 368 220" fill="none" stroke="${brand.accent}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>
  </svg>
  <div class="foot">v${esc(brand.version)}</div>
</body></html>`;

const work = join(tmpdir(), `dmg-bg-${process.pid}`);
mkdirSync(work, { recursive: true });
const html = join(work, "bg.html");
writeFileSync(html, page);
mkdirSync(dirname(out), { recursive: true });
const result = spawnSync(
  browser,
  [
    "--headless=new",
    "--disable-gpu",
    "--hide-scrollbars",
    "--force-device-scale-factor=1",
    `--user-data-dir=${join(work, "profile")}`,
    "--window-size=660,420",
    `--screenshot=${out}`,
    pathToFileURL(html).href,
  ],
  { stdio: "inherit" },
);
rmSync(work, { recursive: true, force: true });
if (result.status !== 0 || !existsSync(out)) {
  console.error("rendering failed");
  process.exit(1);
}
console.log(`wrote ${out.replace(root, ".")}`);
