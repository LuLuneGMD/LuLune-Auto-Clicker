// Writes latest.json, the file the in-app updater reads, from signed release
// files gathered in one folder (CI downloads every platform's files there).
//   node scripts/updater-manifest.mjs <folder> [--notes <file>] [--base-url <url>]
// Each file needs its minisign signature next to it (<file>.sig), made with
// the private key that only exists as the TAURI_SIGNING_PRIVATE_KEY secret.
// Download URLs default to the GitHub release of tag v<version>.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const brand = JSON.parse(readFileSync(join(root, "brand.json"), "utf8"));
const args = process.argv.slice(2);
const option = (name) => {
  const at = args.indexOf(name);
  return at >= 0 ? args[at + 1] : undefined;
};
const folder = args.find((a, i) => !a.startsWith("--") && !args[i - 1]?.startsWith("--"));
if (!folder || !existsSync(folder)) {
  console.error("usage: node scripts/updater-manifest.mjs <folder> [--notes <file>] [--base-url <url>]");
  process.exit(1);
}

const repository = process.env.GITHUB_REPOSITORY || brand.links.repository.replace(/^https:\/\/github\.com\//, "").replace(/\/$/, "");
const baseUrl = option("--base-url") || (repository ? `https://github.com/${repository}/releases/download/v${brand.version}` : "");
if (!baseUrl) {
  console.error("No download location: pass --base-url, or set links.repository in brand.json.");
  process.exit(1);
}

// Which updater targets each kind of file serves. The plugin looks for
// "<os>-<arch>-<bundle>" first, then "<os>-<arch>".
const kinds = [
  { test: (f) => f.endsWith("-setup.exe"), targets: ["windows-x86_64"] },
  { test: (f) => f.endsWith(".app.tar.gz"), targets: ["darwin-aarch64", "darwin-x86_64", "darwin-aarch64-app", "darwin-x86_64-app"] },
  { test: (f) => f.endsWith(".AppImage"), targets: ["linux-x86_64", "linux-x86_64-appimage"] },
  { test: (f) => f.endsWith(".deb"), targets: ["linux-x86_64-deb"] },
  { test: (f) => f.endsWith(".rpm"), targets: ["linux-x86_64-rpm"] },
];

const platforms = {};
for (const file of readdirSync(folder).sort()) {
  const kind = kinds.find((k) => k.test(file));
  if (!kind) continue;
  const sigPath = join(folder, `${file}.sig`);
  if (!existsSync(sigPath)) {
    console.warn(`skipped ${file}: no ${file}.sig`);
    continue;
  }
  const entry = { signature: readFileSync(sigPath, "utf8").trim(), url: `${baseUrl}/${encodeURIComponent(file)}` };
  for (const target of kind.targets) platforms[target] = entry;
  console.log(`${file} -> ${kind.targets.join(", ")}`);
}
if (Object.keys(platforms).length === 0) {
  console.error("No signed release files found.");
  process.exit(1);
}

const notesFile = option("--notes");
const manifest = {
  version: brand.version,
  notes: notesFile && existsSync(notesFile) ? readFileSync(notesFile, "utf8").trim() : "",
  pub_date: new Date().toISOString(),
  platforms,
};
const out = join(folder, "latest.json");
writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`wrote ${out}`);
