// Builds the Windows release files into ./release:
//   <Name>-<version>-setup.exe      our own installer (also the update file)
//   <Name>-<version>-portable.zip   the app plus a "portable" marker
//   <Name>-<version>-setup.exe.sig  when TAURI_SIGNING_PRIVATE_KEY is set (CI)
//
// Optional Authenticode signing (both executables, before the updater
// signature): WINDOWS_CERTIFICATE_PATH (a .pfx) and WINDOWS_CERTIFICATE_PASSWORD.
// Like the updater key, the certificate only ever lives in CI secrets.
//
// Steps: release build of the app, Brotli-compress it into the installer's
// payload, build the installer around it, then zip the portable copy.
//   node scripts/package-win.mjs [--skip-app]
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import zlib from "node:zlib";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const brand = JSON.parse(readFileSync(join(root, "brand.json"), "utf8"));
const skipApp = process.argv.includes("--skip-app");
const isWindows = process.platform === "win32";

const quote = (a) => (/[\s"]/.test(a) ? `"${a.replace(/"/g, '\\"')}"` : a);

function run(command, args, env = {}) {
  // One command line through the shell, so npx.cmd and cargo resolve alike.
  const line = [command, ...args].map(quote).join(" ");
  console.log(`> ${line}`);
  const result = spawnSync(line, { cwd: root, stdio: "inherit", shell: true, env: { ...process.env, ...env } });
  if (result.status !== 0) {
    console.error(`${command} failed (${result.status ?? result.signal})`);
    process.exit(1);
  }
}

function findSigntool() {
  const kits = "C:/Program Files (x86)/Windows Kits/10/bin";
  if (!existsSync(kits)) return null;
  const versions = readdirSync(kits).filter((v) => /^10\./.test(v)).sort().reverse();
  for (const v of versions) {
    const tool = join(kits, v, "x64", "signtool.exe");
    if (existsSync(tool)) return tool;
  }
  return null;
}

const certificate = process.env.WINDOWS_CERTIFICATE_PATH;
function authenticode(file) {
  if (!certificate) return;
  const signtool = findSigntool();
  if (!signtool) {
    console.error("signtool.exe not found (Windows SDK)");
    process.exit(1);
  }
  // Not through run(): the password must not be printed, nor parsed by a shell.
  console.log(`> signtool sign ${file}`);
  const result = spawnSync(
    signtool,
    [
      "sign", "/fd", "SHA256", "/td", "SHA256", "/tr", "http://timestamp.digicert.com",
      "/f", certificate, "/p", process.env.WINDOWS_CERTIFICATE_PASSWORD ?? "", file,
    ],
    { cwd: root, stdio: "inherit" },
  );
  if (result.status !== 0) {
    console.error("signtool failed");
    process.exit(1);
  }
}

if (!isWindows) {
  console.error("The Windows installer is built on Windows (see .github/workflows/release.yml).");
  process.exit(1);
}

const targetDir = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], { cwd: root, encoding: "utf8", maxBuffer: 64 << 20 }),
).target_directory;
const appExe = join(targetDir, "release", `${brand.name}.exe`);

// 1. The app (frontend included), without Tauri's own bundles.
run("node", ["scripts/brand.mjs"]);
if (!skipApp || !existsSync(appExe)) {
  run("npx", ["tauri", "build", "--no-bundle"]);
}
if (!existsSync(appExe)) {
  console.error(`missing ${appExe}`);
  process.exit(1);
}

// 2. The payload: magic, size, CRC-32, Brotli stream (see installer/src/win/payload.rs).
authenticode(appExe);
const exe = readFileSync(appExe);
const started = Date.now();
const packed = zlib.brotliCompressSync(exe, {
  params: {
    [zlib.constants.BROTLI_PARAM_QUALITY]: 11,
    [zlib.constants.BROTLI_PARAM_LGWIN]: 24,
    [zlib.constants.BROTLI_PARAM_SIZE_HINT]: exe.length,
  },
});
const header = Buffer.alloc(20);
header.write("RCPAYLD1", 0, "ascii");
header.writeBigUInt64LE(BigInt(exe.length), 8);
header.writeUInt32LE(zlib.crc32(exe) >>> 0, 16);
const payloadDir = join(root, "installer", "payload");
mkdirSync(payloadDir, { recursive: true });
const payloadPath = join(payloadDir, "payload.bin");
writeFileSync(payloadPath, Buffer.concat([header, packed]));
const mb = (n) => (n / 1e6).toFixed(2);
console.log(`payload: ${mb(exe.length)} MB -> ${mb(packed.length)} MB in ${((Date.now() - started) / 1000).toFixed(1)} s`);

// 3. The installer around it.
run("cargo", ["build", "--release", "-p", "clicker-installer"], { CLICKER_PAYLOAD: payloadPath });
const installerExe = join(targetDir, "release", "clicker-installer.exe");

// 4. Release files.
const out = join(root, "release");
mkdirSync(out, { recursive: true });
const base = `${brand.name}-${brand.version}`;
const setup = join(out, `${base}-setup.exe`);
copyFileSync(installerExe, setup);
authenticode(setup);

const stage = join(targetDir, "portable-stage");
rmSync(stage, { recursive: true, force: true });
mkdirSync(stage, { recursive: true });
copyFileSync(appExe, join(stage, `${brand.name}.exe`));
writeFileSync(
  join(stage, "portable.txt"),
  `${brand.name} portable\r\n\r\nWhile this file sits next to ${brand.name}.exe, settings, statistics and logs\r\nare kept in the Data folder here instead of in your user profile.\r\nDelete this file to use the normal locations.\r\n`,
);
const zip = join(out, `${base}-portable.zip`);
rmSync(zip, { force: true });
run("powershell", [
  "-NoProfile",
  "-Command",
  `Compress-Archive -Path '${join(stage, "*")}' -DestinationPath '${zip}' -CompressionLevel Optimal`,
]);

// 5. Updater signature (the private key only ever exists as a CI secret).
if (process.env.TAURI_SIGNING_PRIVATE_KEY) {
  run("npx", ["tauri", "signer", "sign", setup]);
} else {
  console.log("TAURI_SIGNING_PRIVATE_KEY is not set: no updater signature (fine for local builds).");
}

for (const file of [setup, zip]) {
  console.log(`${file.replace(root, ".")}  ${mb(statSync(file).size)} MB`);
}
