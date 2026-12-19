import { describe, expect, it } from "vitest";
import { DIALOG_SIZE, PAGE_SIZE, stopMessage, windowSize } from "../App";
import { makeT } from "../i18n";
import { cyclesPerSecond } from "../panels/Clicker";
import type { StopReason } from "../lib/types";
import { indicatorColor, remainingText } from "../views/Indicator";
import { safetyShapes } from "../views/Overlay";
import { defaultSettings } from "./tauri";

describe("speed", () => {
  it("converts every unit and respects the limit", () => {
    const s = defaultSettings();
    s.cadence.mode = "rate";
    s.cadence.rate = 120;
    s.cadence.unit = "m";
    expect(cyclesPerSecond(s)).toBeCloseTo(2);
    s.cadence.unit = "s";
    s.cadence.rate = 900;
    expect(cyclesPerSecond(s)).toBe(500);
    s.cadence.extendedLimit = true;
    expect(cyclesPerSecond(s)).toBe(900);
    s.cadence.mode = "interval";
    s.cadence.intervalMs = 40;
    expect(cyclesPerSecond(s)).toBe(25);
  });
});

describe("stop messages", () => {
  const t = makeT("fr");
  const reasons: StopReason[] = [
    { kind: "user" },
    { kind: "clickLimit", clicks: 10 },
    { kind: "timeLimit", seconds: 5 },
    { kind: "corner" },
    { kind: "edge" },
    { kind: "zone", name: "Bouton" },
    { kind: "leftStartZone", name: "Z" },
    { kind: "taskSwitcher" },
    { kind: "processNotAllowed", name: "game.exe" },
    { kind: "processBlocked", name: "game.exe" },
    { kind: "pointsComplete" },
    { kind: "masterSwitchOff" },
    { kind: "inputFailed", detail: "denied" },
    { kind: "settingsChanged" },
    { kind: "shutdown" },
  ];
  it("has a translated sentence for each reason", () => {
    for (const r of reasons) {
      const text = stopMessage(r, t);
      expect(text, r.kind).not.toMatch(/^stop\./);
      expect(text, r.kind).not.toMatch(/\{\w+\}/);
    }
  });
});

describe("overlay shapes", () => {
  it("skips the border two screens share", () => {
    const s = defaultSettings();
    s.failsafe.edgesEnabled = true;
    s.failsafe.edges = { top: 5, right: 5, bottom: 5, left: 5 };
    s.failsafe.cornersEnabled = false;
    const left = { x: 0, y: 0, width: 1920, height: 1080 };
    const right = { x: 1920, y: 0, width: 1920, height: 1080 };
    const { edges } = safetyShapes(s, [left, right]);
    // 4 edges each, minus the shared right/left pair.
    expect(edges).toHaveLength(6);
    expect(edges.some((e) => e.x === 1915 && e.width === 5)).toBe(false);
    expect(edges.some((e) => e.x === 1920 && e.width === 5 && e.height === 1080)).toBe(false);
  });

  it("places corners inside each screen", () => {
    const s = defaultSettings();
    s.failsafe.edgesEnabled = false;
    s.failsafe.cornersEnabled = true;
    s.failsafe.corners = { topLeft: 10, topRight: 10, bottomLeft: 10, bottomRight: 10 };
    const { corners } = safetyShapes(s, [{ x: 0, y: 0, width: 100, height: 50 }]);
    expect(corners).toContainEqual({ x: 90, y: 40, width: 10, height: 10 });
  });
});

describe("indicator", () => {
  it("counts down the time or clicks left", () => {
    const s = defaultSettings();
    s.behavior.language = "en";
    const run = { running: true, origin: null, zone: null, clicks: 40, elapsed: 12, paused: false, point: null };
    expect(remainingText(s, run)).toBeNull();
    s.limits.clicksEnabled = true;
    s.limits.clicks = 100;
    expect(remainingText(s, run)).toBe("60");
    s.limits.timeEnabled = true;
    s.limits.time = 1;
    s.limits.timeUnit = "m";
    s.indicator.countdownStyle = "plain";
    expect(remainingText(s, run)).toBe("0:48");
  });

  it("resolves its colour", () => {
    const s = defaultSettings();
    s.indicator.color = "custom";
    s.indicator.customColor = "#123456";
    expect(indicatorColor(s)).toBe("#123456");
    s.indicator.color = "theme";
    expect(indicatorColor(s)).toBe(s.appearance.accent);
  });
});

describe("window sizes", () => {
  it("fit the content of each page", () => {
    for (const [w, h] of Object.values(PAGE_SIZE)) {
      expect(w).toBeGreaterThanOrEqual(700);
      expect(h).toBeGreaterThanOrEqual(150);
    }
  });

  it("grow while a full-window screen is open", () => {
    expect(windowSize("simple", true, false)[1]).toBeLessThan(DIALOG_SIZE[1]);
    expect(windowSize("simple", true, true)).toEqual([Math.max(PAGE_SIZE.simple[0], DIALOG_SIZE[0]), DIALOG_SIZE[1]]);
    expect(windowSize("settings", false, true)).toEqual(PAGE_SIZE.settings);
  });

  it("grow by the height of the update banner", () => {
    const [w, h] = windowSize("simple", true, false);
    expect(windowSize("simple", true, false, 41)).toEqual([w, h + 41]);
  });
});
