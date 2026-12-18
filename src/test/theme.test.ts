import { describe, expect, it } from "vitest";
import { ACCENTS, hexToRgb, luminance, readableOn, resolvePalette, themeVariables } from "../lib/theme";
import { defaultSettings } from "./tauri";

function contrast(a: string, b: string) {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}

describe("theme", () => {
  it("parses colours", () => {
    expect(hexToRgb("#2fd46b")).toEqual([47, 212, 107]);
    expect(hexToRgb("nope")).toBeNull();
  });

  it("keeps button text readable on every accent", () => {
    for (const a of ACCENTS) expect(contrast(a, readableOn(a)), a).toBeGreaterThanOrEqual(4.5);
  });

  it("uses the selected profile and ignores broken colours", () => {
    const a = defaultSettings().appearance;
    a.theme = "profile";
    a.activeProfile = "p1";
    a.profiles = [{ id: "p1", name: "Mine", base: "light", accent: "#3b9bff", tokens: { bg: "#ffffff", text: "zzz" } }];
    const p = resolvePalette(a);
    expect(p.base).toBe("light");
    expect(p.accent).toBe("#3b9bff");
    expect(p.tokens.bg).toBe("#ffffff");
    expect(p.tokens.text).not.toBe("zzz");
  });

  it("falls back when the profile is gone", () => {
    const a = defaultSettings().appearance;
    a.theme = "profile";
    a.activeProfile = "missing";
    expect(resolvePalette(a).accent).toBe(a.accent);
  });

  it("produces every CSS variable the stylesheet reads", () => {
    const vars = themeVariables(defaultSettings().appearance, "simple");
    for (const name of ["--bg", "--surface", "--text", "--accent", "--accent-text", "--radius", "--font", "--window-opacity"]) {
      expect(vars[name], name).toBeTruthy();
    }
  });
});
