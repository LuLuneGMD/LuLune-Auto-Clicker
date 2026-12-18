// Propagates brand.json (the single place where the app name lives) into the
// files that cannot read it at build time: tauri.conf.json and index.html.
// Rust reads brand.json through build.rs and the frontend imports it directly,
// so renaming the app is one edit of "name" in brand.json.
//
// CI can supply the updater settings without committing them:
//   UPDATER_ENDPOINT=https://…/latest.json UPDATER_PUBKEY=… node scripts/brand.mjs
// writes them into brand.json for that build only.
import { existsSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const brandPath = join(root, "brand.json");
const brand = JSON.parse(readFileSync(brandPath, "utf8"));

export function slugOf(name) {
  return name.toLowerCase().replace(/[^a-z0-9]+/g, "");
}

export function identifierOf(b) {
  return b.identifier && b.identifier.trim() ? b.identifier.trim() : `com.${slugOf(b.name)}.app`;
}

function writeIfChanged(path, text) {
  let before = "";
  try {
    before = readFileSync(path, "utf8");
  } catch {
    // new file
  }
  if (before !== text) {
    writeFileSync(path, text);
    console.log(`brand: updated ${path.replace(root, ".")}`);
  }
}

// -- updater settings from the environment (CI) ---------------------------------
const envEndpoint = process.env.UPDATER_ENDPOINT?.trim();
const envPubkey = process.env.UPDATER_PUBKEY?.trim();
if (envEndpoint || envPubkey) {
  brand.updater.endpoint = envEndpoint || brand.updater.endpoint;
  brand.updater.pubkey = envPubkey || brand.updater.pubkey;
  writeIfChanged(brandPath, `${JSON.stringify(brand, null, 2)}\n`);
}

const slug = slugOf(brand.name);

// -- versions ------------------------------------------------------------------------
const cargoPath = join(root, "Cargo.toml");
const cargo = readFileSync(cargoPath, "utf8").replace(
  /(\[workspace\.package\][^[]*?\nversion = )"[^"]*"/,
  `$1"${brand.version}"`,
);
writeIfChanged(cargoPath, cargo);
const pkgPath = join(root, "package.json");
const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
if (pkg.version !== brand.version) {
  pkg.version = brand.version;
  writeIfChanged(pkgPath, `${JSON.stringify(pkg, null, 2)}\n`);
}

// -- Linux packaging file names ------------------------------------------------------
const linuxDir = join(root, "packaging", "linux");
const ruleName = `70-${slug}.rules`;
for (const file of readdirSync(linuxDir)) {
  if (/^70-.*\.rules$/.test(file) && file !== ruleName && !existsSync(join(linuxDir, ruleName))) {
    renameSync(join(linuxDir, file), join(linuxDir, ruleName));
    console.log(`brand: renamed packaging/linux/${file} to ${ruleName}`);
  }
}
const postinstPath = join(linuxDir, "postinst.sh");
writeIfChanged(postinstPath, readFileSync(postinstPath, "utf8").replace(/[a-z0-9]+-uinput\.conf/g, `${slug}-uinput.conf`));

const confPath = join(root, "src-tauri", "tauri.conf.json");
const conf = JSON.parse(readFileSync(confPath, "utf8"));
conf.productName = brand.name;
conf.mainBinaryName = brand.name;
conf.identifier = identifierOf(brand);
conf.version = brand.version;
conf.bundle.publisher = brand.publisher;
conf.bundle.copyright = `Copyright (c) ${new Date().getFullYear()} ${brand.publisher}`;
conf.bundle.shortDescription = brand.description;
conf.bundle.longDescription = brand.description;
conf.bundle.homepage = brand.links.website || brand.links.repository || undefined;
const linux = conf.bundle.linux;
linux.deb.desktopTemplate = "../packaging/linux/app.desktop";
linux.rpm.desktopTemplate = "../packaging/linux/app.desktop";
const udevFiles = { [`/usr/lib/udev/rules.d/${ruleName}`]: `../packaging/linux/${ruleName}` };
linux.deb.files = udevFiles;
linux.rpm.files = udevFiles;
conf.plugins.updater.endpoints = brand.updater.endpoint ? [brand.updater.endpoint] : [];
conf.plugins.updater.pubkey = brand.updater.pubkey || "";
// Signing needs the private key, which only CI has: local builds skip it.
conf.bundle.createUpdaterArtifacts = Boolean(brand.updater.pubkey && process.env.TAURI_SIGNING_PRIVATE_KEY);
writeIfChanged(confPath, `${JSON.stringify(conf, null, 2)}\n`);

const htmlPath = join(root, "index.html");
const html = readFileSync(htmlPath, "utf8").replace(/<title>.*<\/title>/, `<title>${brand.name}</title>`);
writeIfChanged(htmlPath, html);
