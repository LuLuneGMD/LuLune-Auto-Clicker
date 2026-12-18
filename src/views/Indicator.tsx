// The small always-on-top badge shown while clicking.

import { useEffect, useState } from "react";
import { formatCountdown, formatNumber, resolveLanguage } from "../i18n";
import { api, on } from "../lib/api";
import { applyTheme } from "../lib/theme";
import type { RunState, Settings } from "../lib/types";

const TIME_UNIT = { s: 1, m: 60, h: 3600 } as const;

export function indicatorColor(s: Settings): string {
  const i = s.indicator;
  if (i.color === "custom") return i.customColor;
  if (i.color === "black") return "#000000";
  if (i.color === "white") return "#ffffff";
  return s.appearance.accent;
}

export function remainingText(s: Settings, run: RunState): string | null {
  const lang = resolveLanguage(s.behavior.language);
  if (s.limits.timeEnabled) {
    const left = s.limits.time * TIME_UNIT[s.limits.timeUnit] - run.elapsed;
    return formatCountdown(s.indicator.countdownStyle, lang, left);
  }
  if (s.limits.clicksEnabled) {
    return formatNumber(lang, Math.max(0, s.limits.clicks - run.clicks));
  }
  return null;
}

export function IndicatorView() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [run, setRun] = useState<RunState | null>(null);

  useEffect(() => {
    void api.bootstrap().then((boot) => {
      setSettings(boot.settings);
      setRun(boot.run);
      applyTheme(boot.settings.appearance, "simple");
      document.documentElement.style.setProperty("zoom", "1");
    });
    const subs = [
      on("settings-changed", ({ settings }) => setSettings(settings)),
      on("run-status", setRun),
      on("run-state", setRun),
    ];
    return () => subs.forEach((p) => void p.then((u) => u()));
  }, []);

  if (!settings || !run) return null;
  const i = settings.indicator;
  const text = i.countdown ? remainingText(settings, run) : null;
  const align = i.corner.endsWith("left") ? "flex-start" : "flex-end";
  return (
    <div className="indicator-root" style={{ justifyContent: align, alignItems: i.corner.startsWith("top") ? "flex-start" : "flex-end" }}>
      <div
        className={`indicator-chip bg-${i.background}${i.flash ? " flash" : ""}${run.paused ? " paused" : ""}`}
        style={
          {
            "--ind-color": indicatorColor(settings),
            "--ind-size": `${i.size}px`,
            "--ind-dim": i.flashDim / 100,
            "--ind-bg": i.backgroundStrength / 100,
          } as React.CSSProperties
        }
      >
        <span className="ind-dot" />
        {text && <span className="ind-text">{text}</span>}
      </div>
    </div>
  );
}
