// App state: one small external store read with useSyncExternalStore.
// Settings edits apply locally at once and reach Rust in coalesced batches;
// Rust answers with the sanitized copy.

import { useSyncExternalStore } from "react";
import { api } from "./api";
import type { Bootstrap, Capabilities, Page, RunState, Settings, StatsView, Stopped } from "./types";

export interface Toast {
  id: number;
  kind: "info" | "error" | "stop";
  text: string;
  detail?: string;
  action?: { label: string; run: () => void };
}

export interface State {
  boot: Bootstrap | null;
  settings: Settings | null;
  page: Page;
  run: RunState;
  master: boolean;
  capabilities: Capabilities | null;
  listenerError: string | null;
  stats: StatsView | null;
  toasts: Toast[];
  lastStop: Stopped | null;
  showPermissions: boolean;
  /** Height the update banner takes, in CSS pixels; 0 while there is none. */
  bannerHeight: number;
}

const IDLE: RunState = { running: false, origin: null, zone: null, clicks: 0, elapsed: 0, paused: false, point: null };

type Listener = () => void;

export function createStore<S extends object>(initial: S) {
  let state = initial;
  const listeners = new Set<Listener>();
  return {
    get: () => state,
    set(patch: Partial<S> | ((s: S) => Partial<S>)) {
      const value = typeof patch === "function" ? patch(state) : patch;
      state = { ...state, ...value };
      listeners.forEach((l) => l());
    },
    subscribe(listener: Listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

export const store = createStore<State>({
  boot: null,
  settings: null,
  page: "simple",
  run: IDLE,
  master: true,
  capabilities: null,
  listenerError: null,
  stats: null,
  toasts: [],
  lastStop: null,
  showPermissions: false,
  bannerHeight: 0,
});

export function useApp<T>(selector: (s: State) => T): T {
  return useSyncExternalStore(store.subscribe, () => selector(store.get()));
}

/** Settings are always loaded once the UI renders. */
export function useSettings(): Settings {
  return useApp((s) => s.settings) as Settings;
}

// -- settings sync --------------------------------------------------------

const SEND_DELAY = 120;
let pending: Settings | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let editVersion = 0;

export function hasPendingEdits(): boolean {
  return pending !== null;
}

async function flush() {
  if (!pending) return;
  const sent = pending;
  const version = editVersion;
  pending = null;
  try {
    const sanitized = await api.setSettings(sent);
    // Adopt Rust's copy only if nothing changed meanwhile.
    if (version === editVersion) store.set({ settings: sanitized });
  } catch (error) {
    console.error("settings not saved", error);
  }
}

export function updateSettings(mutate: (draft: Settings) => void) {
  const current = store.get().settings;
  if (!current) return;
  const next = structuredClone(current);
  mutate(next);
  store.set({ settings: next });
  pending = next;
  editVersion += 1;
  clearTimeout(timer);
  timer = setTimeout(flush, SEND_DELAY);
}

/** Replaces the settings with a copy Rust already saved. */
export function adoptSettings(settings: Settings) {
  if (pending) return;
  editVersion += 1;
  store.set({ settings });
}

export function flushSettingsNow(): Promise<void> {
  clearTimeout(timer);
  return flush();
}

// -- toasts ---------------------------------------------------------------

let toastId = 0;

export function toast(t: Omit<Toast, "id">, ms = 4500): number {
  const id = ++toastId;
  store.set((s) => ({ toasts: [...s.toasts.slice(-3), { ...t, id }] }));
  if (ms > 0) setTimeout(() => dismissToast(id), ms);
  return id;
}

export function dismissToast(id: number) {
  store.set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) }));
}

export async function refreshStats() {
  try {
    store.set({ stats: await api.stats() });
  } catch {
    // stats are optional
  }
}
