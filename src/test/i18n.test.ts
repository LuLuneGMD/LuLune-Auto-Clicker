import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { formatCountdown, formatDuration, resolveLanguage, translate } from "../i18n";
import { en } from "../i18n/en";
import { fr } from "../i18n/fr";

const placeholders = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

describe("translations", () => {
  it("French has every English key and nothing else", () => {
    expect(Object.keys(fr).sort()).toEqual(Object.keys(en).sort());
  });

  it("keeps the same placeholders", () => {
    for (const key of Object.keys(en) as (keyof typeof en)[]) {
      expect(placeholders(fr[key]), key).toEqual(placeholders(en[key]));
    }
  });

  it("has no empty strings", () => {
    for (const [key, value] of Object.entries(fr)) expect(value.trim(), key).not.toBe("");
  });

  it("fills variables", () => {
    expect(translate("en", "stop.clickLimit", { clicks: 50 })).toContain("50");
  });

  it("follows the system language in auto mode", () => {
    expect(resolveLanguage("auto", "fr-CA")).toBe("fr");
    expect(resolveLanguage("auto", "de-DE")).toBe("en");
    expect(resolveLanguage("en", "fr-FR")).toBe("en");
  });

  it("formats durations and countdowns", () => {
    expect(formatDuration("en", 3725)).toBe("1 h 2 min");
    expect(formatDuration("en", 65)).toBe("1 min 5 s");
    expect(formatCountdown("plain", "en", 65)).toBe("1:05");
    expect(formatCountdown("plain", "en", 3725)).toBe("1:02:05");
    expect(formatCountdown("short", "en", 4.2)).toBe("5s");
  });
});

// The app is an original work: no other product's name appears in it.
describe("branding", () => {
  const roots = ["src", "src-tauri/src", "crates", "packaging", "assets", "index.html", "brand.json"];
  const files: string[] = [];
  const walk = (p: string) => {
    const full = join(process.cwd(), p);
    let st;
    try {
      st = statSync(full);
    } catch {
      return;
    }
    if (st.isDirectory()) {
      if (p.endsWith("target") || p.endsWith("node_modules")) return;
      for (const e of readdirSync(full)) walk(join(p, e));
    } else if (/\.(ts|tsx|rs|css|html|json|svg|desktop|rules|sh|md|toml)$/.test(p)) files.push(p);
  };
  roots.forEach(walk);

  it("never names the reference project", () => {
    expect(files.length).toBeGreaterThan(30);
    const pattern = new RegExp(["blur", "[\\s_-]*auto[\\s_-]*clicker"].join(""), "i");
    for (const f of files) {
      if (f.endsWith("i18n.test.ts")) continue;
      expect(pattern.test(readFileSync(join(process.cwd(), f), "utf8")), f).toBe(false);
    }
  });
});
