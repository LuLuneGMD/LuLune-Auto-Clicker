// Type-checks the OS layer for the other platforms from this machine:
// `cargo check` of clicker-platform (and clicker-core) for Linux and both Macs.
// Missing targets are installed with rustup. The Tauri app itself needs each
// OS's system libraries, so CI builds it natively on all three.
import { spawnSync } from "node:child_process";

const targets = ["x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-msvc"];
const run = (cmd, args) => spawnSync(cmd, args, { stdio: "inherit", shell: process.platform === "win32" }).status === 0;

const installed = spawnSync("rustup", ["target", "list", "--installed"], { encoding: "utf8", shell: process.platform === "win32" }).stdout ?? "";
let failed = false;
for (const target of targets) {
  if (!installed.includes(target) && !run("rustup", ["target", "add", target])) {
    console.error(`cannot install ${target}`);
    failed = true;
    continue;
  }
  console.log(`\n== ${target}`);
  if (!run("cargo", ["check", "-p", "clicker-platform", "-p", "clicker-core", "--all-targets", "--target", target])) failed = true;
}
process.exit(failed ? 1 : 0);
