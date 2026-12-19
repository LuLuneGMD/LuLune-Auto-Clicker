// Typed access to the Rust side. Every command and event name lives here.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BenchResult,
  Bootstrap,
  Capabilities,
  Page,
  Permission,
  Rect,
  RunState,
  Settings,
  StatsView,
  Stopped,
} from "./types";

export type PresetAction =
  | { kind: "create"; name: string }
  | { kind: "overwrite"; id: string }
  | { kind: "apply"; id: string }
  | { kind: "rename"; id: string; name: string }
  | { kind: "duplicate"; id: string }
  | { kind: "delete"; id: string }
  | { kind: "reorder"; ids: string[] };

export interface TrayLabels {
  show: string;
  hide: string;
  start: string;
  stop: string;
  quit: string;
  idle: string;
  running: string;
}

export const api = {
  bootstrap: () => invoke<Bootstrap>("get_bootstrap"),
  appReady: () => invoke<void>("app_ready"),
  /** Returns the size the window got, smaller when the screen is too small. */
  fitWindow: (width: number, height: number) => invoke<[number, number] | null>("fit_window", { width, height }),
  setSettings: (settings: Settings) => invoke<Settings>("set_settings", { settings }),
  resetSettings: () => invoke<Settings>("reset_settings"),
  exportSettings: (path: string) => invoke<void>("export_settings", { path }),
  importSettings: (path: string) => invoke<Settings>("import_settings", { path }),
  startRun: () => invoke<void>("start_run"),
  stopRun: () => invoke<void>("stop_run"),
  toggleRun: () => invoke<void>("toggle_run"),
  runState: () => invoke<RunState>("run_state"),
  stats: () => invoke<StatsView>("get_stats"),
  resetStats: () => invoke<void>("reset_stats"),
  preset: (action: PresetAction) => invoke<Settings>("preset", { action }),
  presetExport: (ids: string[], path: string) => invoke<void>("preset_export", { ids, path }),
  presetImport: (path: string) => invoke<{ count: number; settings: Settings }>("preset_import", { path }),
  setCapturing: (capturing: boolean) => invoke<void>("set_capturing", { capturing }),
  overlayOpen: (mode: "preview" | "zone" | "points", zoneId?: string | null) =>
    invoke<void>("overlay_open", { mode, zoneId: zoneId ?? null }),
  overlayClose: () => invoke<void>("overlay_close"),
  overlayZone: (rect: Rect, zoneId: string | null) => invoke<Settings>("overlay_zone", { rect, zoneId }),
  overlayPoint: (x: number, y: number) => invoke<Settings>("overlay_point", { x, y }),
  cursorPosition: () => invoke<{ x: number; y: number } | null>("cursor_position"),
  foregroundApp: () => invoke<string | null>("foreground_app"),
  runningApps: () => invoke<string[]>("running_apps"),
  setTrayLabels: (labels: TrayLabels) => invoke<void>("set_tray_labels", { labels }),
  windowClose: () => invoke<void>("window_close"),
  windowMinimize: () => invoke<void>("window_minimize"),
  quit: () => invoke<void>("quit_app"),
  refreshCapabilities: () => invoke<Capabilities>("refresh_capabilities"),
  requestPermission: (permission: Permission) => invoke<void>("request_permission", { permission }),
  retryListener: () => invoke<string | null>("retry_listener"),
  openFolder: (kind: "config" | "logs") => invoke<void>("open_folder", { kind }),
  readUserFile: (path: string) => invoke<ArrayBuffer>("read_sound", { path }),
  relaunchElevated: () => invoke<void>("relaunch_elevated"),
  benchmark: (rate: number, randomize: number | null, seconds: number) =>
    invoke<BenchResult>("benchmark", { rate, randomize, seconds }),
  installInputRule: () => invoke<void>("install_input_rule"),
};

export interface Events {
  "run-state": RunState;
  "run-status": RunState;
  "run-stopped": Stopped;
  "run-error": string;
  "settings-changed": { settings: Settings; external: boolean };
  "stats-changed": null;
  "master-changed": boolean;
  "capture-input": { key: string; down: boolean };
  "elevation-needed": string;
  "permissions-missing": null;
  "overlay-refresh": null;
  navigate: Page;
}

export function on<K extends keyof Events>(name: K, handler: (payload: Events[K]) => void): Promise<UnlistenFn> {
  return listen<Events[K]>(name, (event) => handler(event.payload));
}
