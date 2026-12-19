// The main window.

import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { useEffect, useRef, useState } from "react";
import { goTo, StatusBar, TitleBar, Toasts } from "./components/Chrome";
import { PermissionHelp, UpdateBanner, Welcome } from "./components/Dialogs";
import { isSnowSeason, Snow } from "./components/Snow";
import { formatDuration, type TKey } from "./i18n";
import { api, on } from "./lib/api";
import { matchesEvent } from "./lib/keys";
import { useLocale } from "./lib/locale";
import { playClicks, playSlot } from "./lib/sound";
import { adoptSettings, refreshStats, store, toast, updateSettings, useApp, useSettings } from "./lib/store";
import { applyTheme, pageLook } from "./lib/theme";
import type { Keybinds, Page, Settings, StopReason } from "./lib/types";
import { AdvancedPanel, SimplePanel } from "./panels/Clicker";
import { SettingsPage } from "./panels/Settings";
import { PointsPanel, ZonesPanel } from "./panels/Targets";

/** Window size per page, in CSS pixels at 100 % interface size. */
export const PAGE_SIZE: Record<Page, [number, number]> = {
  simple: [790, 158],
  advanced: [800, 620],
  zones: [780, 540],
  points: [780, 540],
  settings: [900, 640],
};
const STATUS_BAR_HEIGHT = 30;

export function stopMessage(reason: StopReason, t: (k: TKey, v?: Record<string, string | number>) => string): string {
  switch (reason.kind) {
    case "clickLimit":
      return t("stop.clickLimit", { clicks: reason.clicks });
    case "zone":
    case "leftStartZone":
    case "processNotAllowed":
    case "processBlocked":
      return t(`stop.${reason.kind}`, { name: reason.name });
    case "inputFailed":
      return t("stop.inputFailed", { detail: reason.detail });
    default:
      return t(`stop.${reason.kind}` as TKey);
  }
}

function useBackendEvents() {
  const { t, lang } = useLocale();
  const tRef = useRef({ t, lang });
  tRef.current = { t, lang };

  useEffect(() => {
    let lastClicks = 0;
    const subscriptions = [
      on("run-state", (run) => {
        const was = store.get().run.running;
        store.set({ run });
        const s = store.get().settings;
        if (run.running && !was && s) void playSlot(s.sounds.start, s.sounds);
        lastClicks = run.clicks;
      }),
      on("run-status", (run) => {
        const s = store.get().settings;
        if (s && run.running) {
          const cps = run.elapsed > 0 ? run.clicks / run.elapsed : 0;
          playClicks(run.clicks - lastClicks, s.sounds.click, s.sounds, cps);
        }
        lastClicks = run.clicks;
        store.set({ run });
      }),
      on("run-stopped", (stopped) => {
        const { t, lang } = tRef.current;
        store.set({ lastStop: stopped });
        const s = store.get().settings;
        if (!s) return;
        if (stopped.reason.kind !== "shutdown") void playSlot(s.sounds.stop, s.sounds);
        const quiet = stopped.reason.kind === "user" || stopped.reason.kind === "shutdown";
        if (s.behavior.showStopReason && !quiet) {
          toast({
            kind: stopped.reason.kind === "inputFailed" ? "error" : "stop",
            text: stopMessage(stopped.reason, t),
            detail: t("stop.summary", { clicks: stopped.clicks, time: formatDuration(lang, stopped.elapsed) }),
          });
        }
      }),
      on("run-error", (error) => {
        if (error === "permissions") store.set({ showPermissions: true });
        else toast({ kind: "error", text: error });
      }),
      on("settings-changed", ({ settings, external }) => {
        if (external) adoptSettings(settings);
      }),
      on("stats-changed", () => void refreshStats()),
      on("master-changed", (master) => store.set({ master })),
      on("navigate", (page) => goTo(page)),
      on("permissions-missing", async () => {
        store.set({ showPermissions: true, capabilities: await api.refreshCapabilities() });
      }),
      on("elevation-needed", (app) => {
        const { t } = tRef.current;
        toast(
          { kind: "error", text: t("elevation.text", { app }), action: { label: t("elevation.restart"), run: () => void api.relaunchElevated() } },
          9000,
        );
      }),
    ];
    return () => {
      subscriptions.forEach((p) => void p.then((u) => u()));
    };
  }, []);
}

/** Room a full-window screen (welcome, permissions) needs on a small page. */
export const DIALOG_SIZE: [number, number] = [720, 500];

export function windowSize(page: Page, statusBar: boolean, dialog: boolean, banner = 0): [number, number] {
  const [w, h] = PAGE_SIZE[page];
  const height = h + (statusBar ? STATUS_BAR_HEIGHT : 0) + banner;
  return dialog ? [Math.max(w, DIALOG_SIZE[0]), Math.max(height, DIALOG_SIZE[1])] : [w, height];
}

function useWindowSize(page: Page, settings: Settings) {
  const scale = settings.appearance.uiScale / 100;
  const status = settings.appearance.statusBar.enabled;
  const permissions = useApp((s) => s.showPermissions && (s.capabilities?.missingPermissions.length ?? 0) > 0);
  const dialog = !settings.behavior.onboardingDone || permissions;
  const banner = useApp((s) => s.bannerHeight);
  useEffect(() => {
    const [w, h] = windowSize(page, status, dialog, banner);
    void getCurrentWindow()
      .setSize(new LogicalSize(Math.round(w * scale), Math.round(h * scale)))
      .catch(() => undefined);
  }, [page, scale, status, dialog, banner]);
}

const KEYBIND_ACTIONS: Record<keyof Keybinds, (d: Settings) => void | Page> = {
  showSimple: () => "simple",
  showAdvanced: () => "advanced",
  showZones: () => "zones",
  showPoints: () => "points",
  showSettings: () => "settings",
  toggleActivation: (d) => void (d.hotkeys.activation = d.hotkeys.activation === "toggle" ? "hold" : "toggle"),
  toggleInputKind: (d) => void (d.input.kind = d.input.kind === "mouse" ? "keyboard" : "mouse"),
  toggleDoubleClick: (d) => void (d.timing.doubleClick = !d.timing.doubleClick),
  toggleDutyMode: (d) => void (d.timing.dutyMode = d.timing.dutyMode === "click" ? "hold" : "click"),
  toggleRandomize: (d) => void (d.timing.randomizeEnabled = !d.timing.randomizeEnabled),
  toggleLimits: (d) => {
    const on = !(d.limits.clicksEnabled || d.limits.timeEnabled);
    d.limits.clicksEnabled = on;
    d.limits.timeEnabled = on;
  },
  toggleCorners: (d) => void (d.failsafe.cornersEnabled = !d.failsafe.cornersEnabled),
  toggleEdges: (d) => void (d.failsafe.edgesEnabled = !d.failsafe.edgesEnabled),
  toggleZones: (d) => void (d.zones.enabled = !d.zones.enabled),
  togglePoints: (d) => void (d.points.enabled = !d.points.enabled),
  toggleStopWhenComplete: (d) => void (d.points.stopWhenComplete = !d.points.stopWhenComplete),
};

function useKeybinds(settings: Settings) {
  const keybinds = settings.hotkeys.keybinds;
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "SELECT" || target.tagName === "TEXTAREA")) return;
      for (const [name, binding] of Object.entries(keybinds) as [keyof Keybinds, string][]) {
        if (!binding || !matchesEvent(binding, e)) continue;
        e.preventDefault();
        const action = KEYBIND_ACTIONS[name];
        if (name.startsWith("show")) {
          goTo(action(store.get().settings as Settings) as Page);
        } else {
          updateSettings((d) => void action(d));
        }
        return;
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [keybinds]);
}

/** Shows the safety areas on screen for a moment after they change. */
function useStopAreaPreview(settings: Settings) {
  const key = JSON.stringify([
    settings.failsafe.cornersEnabled && settings.failsafe.corners,
    settings.failsafe.edgesEnabled && settings.failsafe.edges,
    settings.zones.enabled && settings.zones.list.map((z) => [z.x, z.y, z.width, z.height, z.action, z.enabled]),
  ]);
  // Compare with the last areas seen, not a "first run" flag: effects can run
  // twice for one change (React StrictMode), which must not open a preview.
  const seen = useRef(key);
  const enabled = settings.behavior.stopOverlay;
  useEffect(() => {
    if (seen.current === key) return;
    seen.current = key;
    if (!enabled) return;
    const id = setTimeout(() => void api.overlayOpen("preview").catch(() => undefined), 350);
    return () => clearTimeout(id);
  }, [key, enabled]);
}

function useTrayLabels() {
  const { t } = useLocale();
  useEffect(() => {
    void api
      .setTrayLabels({
        show: t("tray.show"),
        hide: t("tray.hide"),
        start: t("tray.start"),
        stop: t("tray.stop"),
        quit: t("tray.quit"),
        idle: t("tray.idle"),
        running: t("tray.running"),
      })
      .catch(() => undefined);
  }, [t]);
}

function BackgroundImage({ path }: { path: string }) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!path) {
      setUrl(null);
      return;
    }
    let revoked: string | null = null;
    void api
      .readUserFile(path)
      .then((bytes) => {
        revoked = URL.createObjectURL(new Blob([bytes]));
        setUrl(revoked);
      })
      .catch(() => setUrl(null));
    return () => {
      if (revoked) URL.revokeObjectURL(revoked);
    };
  }, [path]);
  if (!url) return null;
  return <div className="bg-image" style={{ backgroundImage: `url(${url})` }} aria-hidden="true" />;
}

export function App() {
  const settings = useSettings();
  const page = useApp((s) => s.page);
  const running = useApp((s) => s.run.running);
  useBackendEvents();
  useWindowSize(page, settings);
  useKeybinds(settings);
  useStopAreaPreview(settings);
  useTrayLabels();

  useEffect(() => {
    applyTheme(settings.appearance, page);
  }, [settings.appearance, page]);

  const navigated = useRef({ from: page, yet: false });
  if (page !== navigated.current.from) navigated.current.yet = true;

  const look = pageLook(settings.appearance, page);
  const snow = settings.appearance.snow && !settings.appearance.reduceMotion && isSnowSeason();
  const Panel = { simple: SimplePanel, advanced: AdvancedPanel, zones: ZonesPanel, points: PointsPanel, settings: SettingsPage }[page];

  return (
    <div className={`app page-${page}${running ? " is-running" : ""}`}>
      <BackgroundImage path={look.image} />
      {snow && <Snow amount={settings.appearance.snowAmount} pauseUnfocused={settings.appearance.snowPauseUnfocused} />}
      <TitleBar />
      <UpdateBanner />
      <main className={navigated.current.yet ? "content entering" : "content"} key={page}>
        <Panel />
      </main>
      <StatusBar />
      <Toasts />
      <Welcome />
      <PermissionHelp />
    </div>
  );
}
