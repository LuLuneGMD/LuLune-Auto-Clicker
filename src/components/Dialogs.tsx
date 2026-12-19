// Full-window screens: welcome, permission help; and the update banner.

import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { useLocale } from "../lib/locale";
import { store, toast, updateSettings, useApp, useSettings } from "../lib/store";
import type { Permission } from "../lib/types";
import { Icon } from "./Icon";
import { Button } from "./ui";

export function Welcome() {
  const { t, key } = useLocale();
  const settings = useSettings();
  const name = useApp((s) => s.boot?.brand.name ?? "");
  if (settings.behavior.onboardingDone) return null;
  const finish = () =>
    updateSettings((s) => {
      s.behavior.onboardingDone = true;
    });
  return (
    <div className="screen" role="dialog" aria-modal="true" aria-labelledby="welcome-title">
      <div className="screen-card welcome">
        <img className="logo" src="/logo.svg" alt="" width={56} height={56} />
        <h2 id="welcome-title">{t("welcome.title", { name })}</h2>
        <p className="muted">{t("welcome.text")}</p>
        <ol className="steps">
          <li>
            <Icon name="keyboard" size={18} />
            <span>{t("welcome.step1", { key: key(settings.hotkeys.hotkey) || "—" })}</span>
          </li>
          <li>
            <Icon name="shield" size={18} />
            <span>{t("welcome.step2")}</span>
          </li>
          <li>
            <Icon name="advanced" size={18} />
            <span>{t("welcome.step3")}</span>
          </li>
        </ol>
        <Button kind="primary" onClick={finish}>
          {t("welcome.start")}
        </Button>
      </div>
    </div>
  );
}

const PERM_TEXT: Record<Permission, "perm.accessibility" | "perm.inputMonitoring" | "perm.inputDevices"> = {
  accessibility: "perm.accessibility",
  inputMonitoring: "perm.inputMonitoring",
  inputDevices: "perm.inputDevices",
};

export function PermissionHelp() {
  const { t } = useLocale();
  const show = useApp((s) => s.showPermissions);
  const caps = useApp((s) => s.capabilities);
  const name = useApp((s) => s.boot?.brand.name ?? "");
  const [busy, setBusy] = useState(false);
  const missing = caps?.missingPermissions ?? [];

  useEffect(() => {
    if (!show) return;
    // Permissions are granted in another app: re-check when we get focus back.
    const recheck = () => void check(false);
    window.addEventListener("focus", recheck);
    const id = setInterval(recheck, 2500);
    return () => {
      window.removeEventListener("focus", recheck);
      clearInterval(id);
    };
  }, [show]);

  if (!show) return null;

  async function check(closeIfDone = true) {
    const capabilities = await api.refreshCapabilities();
    const listenerError = await api.retryListener();
    store.set({ capabilities, listenerError });
    if (capabilities.missingPermissions.length === 0 && closeIfDone) store.set({ showPermissions: false });
  }

  const all: Permission[] = caps?.os === "macos" ? ["accessibility", "inputMonitoring"] : ["inputDevices"];

  return (
    <div className="screen" role="dialog" aria-modal="true" aria-labelledby="perm-title">
      <div className="screen-card permissions">
        <Icon name="shield" size={34} className="screen-icon" />
        <h2 id="perm-title">{t("perm.title", { name })}</h2>
        <p className="muted">{t("perm.text")}</p>
        <ul className="perm-list">
          {all.map((p) => {
            const granted = !missing.includes(p);
            return (
              <li key={p} className={granted ? "granted" : ""}>
                <Icon name={granted ? "check" : "alert"} size={16} />
                <span>{t(PERM_TEXT[p], { name })}</span>
                {granted ? (
                  <span className="badge ok">{t("perm.granted")}</span>
                ) : p === "inputDevices" ? (
                  <Button
                    size="sm"
                    kind="primary"
                    disabled={busy}
                    onClick={async () => {
                      setBusy(true);
                      try {
                        await api.installInputRule();
                        toast({ kind: "info", text: t("maintenance.ruleInstalled") });
                        await check();
                      } catch (e) {
                        toast({ kind: "error", text: String(e) });
                      } finally {
                        setBusy(false);
                      }
                    }}
                  >
                    {t("perm.install")}
                  </Button>
                ) : (
                  <Button size="sm" kind="primary" onClick={() => void api.requestPermission(p)}>
                    {t("perm.open")}
                  </Button>
                )}
              </li>
            );
          })}
        </ul>
        <div className="screen-actions">
          <Button kind="ghost" onClick={() => store.set({ showPermissions: false })}>
            {t("perm.later")}
          </Button>
          <Button icon="refresh" onClick={() => void check()}>
            {t("perm.check")}
          </Button>
        </div>
      </div>
    </div>
  );
}

interface PendingUpdate {
  version: string;
  notes: string;
  install: (progress: (pct: number) => void) => Promise<void>;
}

/** Must match .update-banner and .update-notes in app.css. */
export const BANNER_HEIGHT = 41;
const NOTES_HEIGHT = 152;

export function UpdateBanner() {
  const { t } = useLocale();
  const enabled = useApp((s) => !!s.boot?.brand.updater);
  const check = useApp((s) => s.settings?.behavior.checkUpdates ?? false);
  const name = useApp((s) => s.boot?.brand.name ?? "");
  const [update, setUpdate] = useState<PendingUpdate | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [notes, setNotes] = useState(false);
  const [hidden, setHidden] = useState(false);

  useEffect(() => {
    if (!enabled || !check) return;
    let cancelled = false;
    const id = setTimeout(async () => {
      try {
        const { check: checkUpdate } = await import("@tauri-apps/plugin-updater");
        const found = await checkUpdate();
        if (!found || cancelled) return;
        setUpdate({
          version: found.version,
          notes: found.body ?? "",
          install: async (onProgress) => {
            let total = 0;
            let done = 0;
            await found.downloadAndInstall((event) => {
              if (event.event === "Started") total = event.data.contentLength ?? 0;
              if (event.event === "Progress") {
                done += event.data.chunkLength;
                onProgress(total > 0 ? Math.round((done / total) * 100) : 0);
              }
              if (event.event === "Finished") onProgress(100);
            });
            const { relaunch } = await import("@tauri-apps/plugin-process");
            await relaunch();
          },
        });
      } catch (e) {
        console.warn("update check failed", e);
      }
    }, 4000);
    return () => {
      cancelled = true;
      clearTimeout(id);
    };
  }, [enabled, check]);

  // The window grows by as much, so the banner never covers the page.
  const height = !update || hidden ? 0 : BANNER_HEIGHT + (notes ? NOTES_HEIGHT : 0);
  useEffect(() => store.set({ bannerHeight: height }), [height]);

  if (!update || hidden) return null;
  return (
    <div className="update-banner" role="status">
      <Icon name="download" size={16} />
      <span className="grow">{t("update.available", { name, version: update.version })}</span>
      {progress === null ? (
        <>
          {update.notes && (
            <button type="button" className="link" onClick={() => setNotes(!notes)}>
              {t("update.notes")}
            </button>
          )}
          <Button size="sm" kind="ghost" onClick={() => setHidden(true)}>
            {t("update.later")}
          </Button>
          <Button
            size="sm"
            kind="primary"
            onClick={async () => {
              setProgress(0);
              try {
                await update.install(setProgress);
              } catch (e) {
                setProgress(null);
                toast({ kind: "error", text: t("update.failed", { error: String(e) }) }, 8000);
              }
            }}
          >
            {t("update.install")}
          </Button>
        </>
      ) : (
        <span className="update-progress">
          <span className="bar" style={{ width: `${progress}%` }} />
          <span className="label">{progress < 100 ? t("update.downloading", { percent: progress }) : t("update.installing")}</span>
        </span>
      )}
      {notes && <pre className="update-notes">{update.notes}</pre>}
    </div>
  );
}
