// Window chrome: title bar with navigation, the status bar and toasts.

import { api } from "../lib/api";
import { formatNumber } from "../i18n";
import { useLocale } from "../lib/locale";
import { dismissToast, store, updateSettings, useApp, useSettings } from "../lib/store";
import type { Page } from "../lib/types";
import { Icon, type IconName } from "./Icon";

const NAV: { page: Page; icon: IconName; key: "nav.simple" | "nav.advanced" | "nav.zones" | "nav.points" }[] = [
  { page: "simple", icon: "simple", key: "nav.simple" },
  { page: "advanced", icon: "advanced", key: "nav.advanced" },
  { page: "zones", icon: "zones", key: "nav.zones" },
  { page: "points", icon: "points", key: "nav.points" },
];

export function goTo(page: Page) {
  store.set({ page });
  if (page !== "settings") {
    updateSettings((s) => {
      s.behavior.panel = page;
    });
  }
}

export function TitleBar() {
  const { t } = useLocale();
  const page = useApp((s) => s.page);
  const running = useApp((s) => s.run.running);
  const paused = useApp((s) => s.run.paused);
  const name = useApp((s) => s.boot?.brand.name ?? "");
  const settings = useSettings();
  const pinned = settings.behavior.alwaysOnTop;
  const advanced = settings.behavior.advancedEnabled;

  return (
    <header className="titlebar" data-tauri-drag-region>
      <nav className="nav" aria-label="Pages">
        {NAV.filter((n) => advanced || n.page === "simple").map((n) => (
          <button
            key={n.page}
            type="button"
            className={`nav-btn${page === n.page ? " active" : ""}`}
            title={t(n.key)}
            aria-label={t(n.key)}
            aria-current={page === n.page ? "page" : undefined}
            onClick={() => goTo(n.page)}
          >
            <Icon name={n.icon} size={17} />
          </button>
        ))}
        <span className="nav-sep" />
        <button
          type="button"
          className={`nav-btn${page === "settings" ? " active" : ""}`}
          title={t("nav.settings")}
          aria-label={t("nav.settings")}
          onClick={() => goTo("settings")}
        >
          <Icon name="settings" size={17} />
        </button>
      </nav>
      <div className="title" data-tauri-drag-region>
        <span className={`run-dot${running ? (paused ? " paused" : " on") : ""}`} aria-hidden="true" />
        <span className="app-name" data-tauri-drag-region>
          {name}
        </span>
      </div>
      <div className="window-buttons">
        <button
          type="button"
          className={`win-btn${pinned ? " active" : ""}`}
          title={pinned ? t("nav.unpin") : t("nav.pin")}
          aria-label={pinned ? t("nav.unpin") : t("nav.pin")}
          aria-pressed={pinned}
          onClick={() =>
            updateSettings((s) => {
              s.behavior.alwaysOnTop = !pinned;
            })
          }
        >
          <Icon name="pin" size={16} />
        </button>
        <button type="button" className="win-btn" title={t("nav.minimize")} aria-label={t("nav.minimize")} onClick={() => void api.windowMinimize()}>
          <Icon name="minimize" size={16} />
        </button>
        <button type="button" className="win-btn close" title={t("nav.close")} aria-label={t("nav.close")} onClick={() => void api.windowClose()}>
          <Icon name="close" size={16} />
        </button>
      </div>
      <div className={`accent-line${running ? " running" : ""}`} aria-hidden="true" />
    </header>
  );
}

export function StatusBar() {
  const { t, lang, key } = useLocale();
  const settings = useSettings();
  const run = useApp((s) => s.run);
  const master = useApp((s) => s.master);
  const version = useApp((s) => s.boot?.brand.version ?? "");
  const bar = settings.appearance.statusBar;
  if (!bar.enabled) return null;
  const preset = settings.presets.find((p) => p.id === settings.activePreset);
  const hotkey = settings.hotkeys.hotkey;
  const cps = run.elapsed > 0.3 ? run.clicks / run.elapsed : 0;

  let status: string;
  if (run.running) {
    status = run.paused
      ? t("run.paused")
      : `${formatNumber(lang, run.clicks)} ${t("run.clicks")} · ${formatNumber(lang, cps, 1)} ${t("run.cps")}`;
  } else if (!hotkey) {
    status = t("run.noHotkey");
  } else if (!master) {
    status = t("run.masterOff");
  } else {
    status = t(settings.hotkeys.activation === "hold" ? "run.holdHint" : "run.hotkeyHint", { key: key(hotkey) });
  }

  const scale = settings.appearance.uiScale;
  const setScale = (v: number) =>
    updateSettings((s) => {
      s.appearance.uiScale = Math.min(200, Math.max(50, v));
    });

  return (
    <footer className="statusbar">
      {bar.showSound && (
        <button
          type="button"
          className="status-btn"
          title={settings.sounds.muted ? t("sounds.unmute") : t("sounds.mute")}
          aria-label={settings.sounds.muted ? t("sounds.unmute") : t("sounds.mute")}
          onClick={() =>
            updateSettings((s) => {
              s.sounds.muted = !s.sounds.muted;
            })
          }
        >
          <Icon name={settings.sounds.muted ? "soundOff" : "soundOn"} size={15} />
        </button>
      )}
      {bar.showPreset && (
        <button type="button" className="status-chip" onClick={() => store.set({ page: "settings" })} title={t("settings.presets")}>
          <Icon name="layers" size={13} />
          <span>{preset?.name ?? t("status.noPreset")}</span>
        </button>
      )}
      <span className={`status-text${run.running ? " live" : ""}`}>{status}</span>
      <span className="grow" />
      {bar.showScale && (
        <span className="scale">
          <button type="button" className="status-btn" title={t("status.scaleDown")} aria-label={t("status.scaleDown")} onClick={() => setScale(scale - 10)}>
            <Icon name="minus" size={13} />
          </button>
          <span className="scale-value">{scale}%</span>
          <button type="button" className="status-btn" title={t("status.scaleUp")} aria-label={t("status.scaleUp")} onClick={() => setScale(scale + 10)}>
            <Icon name="plus" size={13} />
          </button>
        </span>
      )}
      {bar.showVersion && <span className="version">v{version}</span>}
    </footer>
  );
}

export function Toasts() {
  const toasts = useApp((s) => s.toasts);
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((toast) => (
        <div key={toast.id} className={`toast ${toast.kind}`}>
          <Icon name={toast.kind === "error" ? "alert" : toast.kind === "stop" ? "stop" : "info"} size={15} />
          <div className="toast-text">
            <span>{toast.text}</span>
            {toast.detail && <small>{toast.detail}</small>}
          </div>
          {toast.action && (
            <button
              type="button"
              className="toast-action"
              onClick={() => {
                toast.action?.run();
                dismissToast(toast.id);
              }}
            >
              {toast.action.label}
            </button>
          )}
          <button type="button" className="toast-close" aria-label="×" onClick={() => dismissToast(toast.id)}>
            <Icon name="close" size={12} />
          </button>
        </div>
      ))}
    </div>
  );
}
