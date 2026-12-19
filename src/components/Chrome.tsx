// Window chrome: title bar with navigation, the status bar and toasts.

import { api } from "../lib/api";
import { formatNumber } from "../i18n";
import { useLocale } from "../lib/locale";
import { dismissToast, store, updateSettings, useApp, useSettings } from "../lib/store";
import type { Page } from "../lib/types";
import { Icon } from "./Icon";

const TABS: Page[] = ["simple", "advanced", "zones", "points", "settings"];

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
    <header className={`titlebar${running ? (paused ? " paused" : " running") : ""}`} data-tauri-drag-region>
      <span className="app-name" data-tauri-drag-region>
        {name}
      </span>
      <nav className="tabs">
        {TABS.filter((p) => advanced || p === "simple" || p === "settings").map((p) => (
          <button key={p} type="button" className="tab" aria-current={page === p ? "page" : undefined} onClick={() => goTo(p)}>
            {t(`nav.${p}`)}
          </button>
        ))}
      </nav>
      <span className="grow" data-tauri-drag-region />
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
        <button type="button" className="status-preset" onClick={() => store.set({ page: "settings" })} title={t("settings.presets")}>
          {preset?.name ?? t("status.noPreset")}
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
