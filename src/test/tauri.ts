// A stand-in for the Rust commands.

import type { Settings } from "../lib/types";
import defaults from "./default-settings.json";

export const calls: { cmd: string; args: unknown }[] = [];
const handlers = new Map<string, (args: any) => unknown>();

export function handle(cmd: string, fn: (args: any) => unknown) {
  handlers.set(cmd, fn);
}

export function resetTauri() {
  calls.length = 0;
  handlers.clear();
}

export async function invoke(cmd: string, args?: unknown): Promise<unknown> {
  calls.push({ cmd, args });
  const fn = handlers.get(cmd);
  return fn ? fn(args) : null;
}

/** A fresh copy of the settings Rust starts with. */
export function defaultSettings(): Settings {
  return structuredClone(defaults) as unknown as Settings;
}

import { store } from "../lib/store";
import type { Bootstrap, Capabilities } from "../lib/types";

export const WINDOWS_CAPS: Capabilities = {
  backend: "windows",
  os: "windows",
  cursorPosition: true,
  foregroundApp: true,
  elevation: true,
  hideFromCapture: true,
  tintedAppIcon: true,
  missingPermissions: [],
  limitations: [],
};

/** Puts the store in the state the app has after start-up. */
export function bootStore(settings = defaultSettings(), capabilities = WINDOWS_CAPS) {
  settings.behavior.language = "en";
  const boot: Bootstrap = {
    settings,
    capabilities,
    listenerError: null,
    brand: { name: "RustClicker", version: "1.0.0", publisher: "", accent: "#2fd46b", website: "", repository: "", updater: false },
    run: { running: false, origin: null, zone: null, clicks: 0, elapsed: 0, paused: false, point: null },
    master: true,
    paths: { config: "/cfg", logs: "/logs", logFile: "/logs/app.log", portable: false },
    firstRun: false,
    recovered: false,
    elevated: false,
    startPage: null,
  };
  store.set({ boot, settings, capabilities, run: boot.run, page: "simple", toasts: [], showPermissions: false, listenerError: null });
  return boot;
}
