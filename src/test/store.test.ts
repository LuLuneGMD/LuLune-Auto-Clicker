import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { adoptSettings, store, toast, updateSettings } from "../lib/store";
import { bootStore, calls, handle, resetTauri } from "./tauri";
import type { Settings } from "../lib/types";

describe("settings sync", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    resetTauri();
    bootStore();
  });
  afterEach(() => vi.useRealTimers());

  it("applies edits at once and sends one batch", async () => {
    handle("set_settings", ({ settings }: { settings: Settings }) => settings);
    updateSettings((d) => void (d.cadence.rate = 40));
    updateSettings((d) => void (d.cadence.rate = 41));
    updateSettings((d) => void (d.cadence.rate = 42));
    expect(store.get().settings?.cadence.rate).toBe(42);
    expect(calls.filter((c) => c.cmd === "set_settings")).toHaveLength(0);
    await vi.advanceTimersByTimeAsync(200);
    const sent = calls.filter((c) => c.cmd === "set_settings");
    expect(sent).toHaveLength(1);
    expect((sent[0]!.args as { settings: Settings }).settings.cadence.rate).toBe(42);
  });

  it("adopts the sanitized copy Rust returns", async () => {
    handle("set_settings", ({ settings }: { settings: Settings }) => ({ ...settings, cadence: { ...settings.cadence, rate: 500 } }));
    updateSettings((d) => void (d.cadence.rate = 99999));
    await vi.advanceTimersByTimeAsync(200);
    expect(store.get().settings?.cadence.rate).toBe(500);
  });

  it("does not overwrite an edit made while saving", async () => {
    let release: (v: Settings) => void = () => undefined;
    handle("set_settings", ({ settings }: { settings: Settings }) => new Promise<Settings>((r) => (release = () => r(settings))));
    updateSettings((d) => void (d.cadence.rate = 10));
    await vi.advanceTimersByTimeAsync(200);
    updateSettings((d) => void (d.cadence.rate = 11));
    release(store.get().settings!);
    await vi.advanceTimersByTimeAsync(0);
    expect(store.get().settings?.cadence.rate).toBe(11);
  });

  it("ignores outside copies while an edit is pending", () => {
    updateSettings((d) => void (d.cadence.rate = 77));
    const other = structuredClone(store.get().settings!);
    other.cadence.rate = 1;
    adoptSettings(other);
    expect(store.get().settings?.cadence.rate).toBe(77);
  });

  it("keeps at most four toasts and removes them on time", async () => {
    for (let i = 0; i < 6; i++) toast({ kind: "info", text: `t${i}` }, 1000);
    expect(store.get().toasts.map((t) => t.text)).toEqual(["t2", "t3", "t4", "t5"]);
    await vi.advanceTimersByTimeAsync(1100);
    expect(store.get().toasts).toHaveLength(0);
  });
});
