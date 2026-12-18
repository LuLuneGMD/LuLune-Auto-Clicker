// Turns the appearance settings into CSS custom properties.

import type { Appearance, Page, PageLook } from "./types";

export const TOKENS = ["bg", "surface", "raised", "input", "border", "text", "muted", "danger", "warning"] as const;
export type Token = (typeof TOKENS)[number];

export const BASE: Record<"dark" | "light", Record<Token, string>> = {
  dark: {
    bg: "#0f1216",
    surface: "#161a20",
    raised: "#1e232b",
    input: "#11151a",
    border: "#272d36",
    text: "#e9ecf1",
    muted: "#8b94a1",
    danger: "#f0605a",
    warning: "#f2b54a",
  },
  light: {
    bg: "#eef1f5",
    surface: "#ffffff",
    raised: "#f4f6f9",
    input: "#f7f9fb",
    border: "#d9dee5",
    text: "#171b21",
    muted: "#5d6672",
    danger: "#d93f38",
    warning: "#b87908",
  },
};

export const ACCENTS = ["#2fd46b", "#3b9bff", "#8b6cff", "#ff6bb5", "#ff8a3d", "#f5c84b", "#20c9c0", "#e9ecf1"];

const FONTS: Record<Appearance["font"], string> = {
  inter: "'Inter Variable', 'Inter', system-ui, sans-serif",
  system: "system-ui, -apple-system, 'Segoe UI', 'Ubuntu', sans-serif",
  rounded: "ui-rounded, 'SF Pro Rounded', 'Nunito', 'Varela Round', system-ui, sans-serif",
  mono: "ui-monospace, 'Cascadia Code', 'SF Mono', 'JetBrains Mono', Menlo, monospace",
};

const TITLE_FONTS: Record<Appearance["titleFont"], string | null> = {
  default: null,
  fancy: "'Inter Variable', system-ui, sans-serif",
  serif: "'Iowan Old Style', 'Palatino Linotype', Georgia, serif",
  mono: FONTS.mono,
};

export function hexToRgb(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1] ?? "0", 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** WCAG relative luminance. */
export function luminance(hex: string): number {
  const rgb = hexToRgb(hex);
  if (!rgb) return 0;
  const [r, g, b] = rgb.map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Black or white text, whichever reads better on `hex`. */
export function readableOn(hex: string): string {
  const l = luminance(hex);
  const dark = "#0b0d10";
  const onDark = (l + 0.05) / (luminance(dark) + 0.05);
  const onWhite = 1.05 / (l + 0.05);
  return onDark >= onWhite ? dark : "#ffffff";
}

export function withAlpha(hex: string, alpha: number): string {
  const rgb = hexToRgb(hex);
  return rgb ? `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${alpha})` : hex;
}

export function resolvePalette(a: Appearance): { tokens: Record<Token, string>; accent: string; base: "dark" | "light" } {
  if (a.theme === "profile") {
    const profile = a.profiles.find((p) => p.id === a.activeProfile);
    if (profile) {
      const base = profile.base === "light" ? "light" : "dark";
      const tokens = { ...BASE[base] };
      for (const t of TOKENS) {
        const v = profile.tokens[t];
        if (v && hexToRgb(v)) tokens[t] = v;
      }
      return { tokens, accent: hexToRgb(profile.accent) ? profile.accent : a.accent, base };
    }
  }
  const base = a.theme === "light" ? "light" : "dark";
  return { tokens: { ...BASE[base] }, accent: a.accent, base };
}

export function pageLook(a: Appearance, page: Page): PageLook {
  return (a.perPageLook && a.pageLooks[page]) || a.look;
}

export function themeVariables(a: Appearance, page: Page): Record<string, string> {
  const { tokens, accent, base } = resolvePalette(a);
  const look = pageLook(a, page);
  const vars: Record<string, string> = {};
  for (const t of TOKENS) vars[`--${t}`] = tokens[t];
  vars["--accent"] = accent;
  vars["--accent-text"] = readableOn(accent);
  vars["--accent-soft"] = withAlpha(accent, base === "dark" ? 0.16 : 0.14);
  vars["--accent-line"] = withAlpha(accent, 0.45);
  vars["--danger-soft"] = withAlpha(tokens.danger, 0.15);
  vars["--warning-soft"] = withAlpha(tokens.warning, 0.15);
  vars["--radius"] = `${a.radius}px`;
  vars["--radius-sm"] = `${Math.max(0, Math.round(a.radius * 0.6))}px`;
  vars["--font"] = FONTS[a.font];
  vars["--title-font"] = TITLE_FONTS[a.titleFont] ?? FONTS[a.font];
  vars["--title-weight"] = a.titleFont === "fancy" ? "800" : "650";
  vars["--title-spacing"] = a.titleFont === "fancy" ? "-0.02em" : "0";
  vars["--window-opacity"] = String(look.windowOpacity / 100);
  vars["--panel-opacity"] = String(look.panelOpacity / 100);
  vars["--panel-blur"] = `${look.panelBlur}px`;
  vars["--image-opacity"] = String(look.imageOpacity / 100);
  vars["--image-blur"] = `${look.imageBlur}px`;
  vars["--scheme"] = base;
  return vars;
}

export function applyTheme(a: Appearance, page: Page, root: HTMLElement = document.documentElement) {
  const vars = themeVariables(a, page);
  for (const [k, v] of Object.entries(vars)) root.style.setProperty(k, v);
  const scheme = vars["--scheme"] ?? "dark";
  root.style.colorScheme = scheme;
  root.dataset.theme = scheme;
  root.dataset.motion = a.reduceMotion ? "reduced" : "full";
  root.style.setProperty("zoom", String(a.uiScale / 100));
}
