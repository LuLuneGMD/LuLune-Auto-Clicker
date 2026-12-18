import { en, type Strings, type TKey } from "./en";
import { fr } from "./fr";
import type { Language } from "../lib/types";

export type { TKey };
export type Lang = "en" | "fr";

const tables: Record<Lang, Strings> = { en, fr };

export function resolveLanguage(choice: Language, systemLanguage = navigator.language): Lang {
  if (choice === "en" || choice === "fr") return choice;
  return systemLanguage.toLowerCase().startsWith("fr") ? "fr" : "en";
}

export type Vars = Record<string, string | number>;

export function translate(lang: Lang, key: TKey, vars?: Vars): string {
  const text = tables[lang][key] ?? en[key] ?? key;
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (match, name: string) => (name in vars ? String(vars[name]) : match));
}

export type T = (key: TKey, vars?: Vars) => string;

export function makeT(lang: Lang): T {
  return (key, vars) => translate(lang, key, vars);
}

export function formatNumber(lang: Lang, value: number, digits = 0): string {
  return new Intl.NumberFormat(lang, { maximumFractionDigits: digits, minimumFractionDigits: 0 }).format(value);
}

/** 3725 → "1 h 2 min", 65 → "1 min 5 s", 4.2 → "4.2 s" */
export function formatDuration(lang: Lang, seconds: number): string {
  const s = Math.max(0, seconds);
  if (s < 60) return `${formatNumber(lang, s, s < 10 ? 1 : 0)} s`;
  const total = Math.round(s);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const rest = total % 60;
  if (h > 0) return m > 0 ? `${h} h ${m} min` : `${h} h`;
  return rest > 0 ? `${m} min ${rest} s` : `${m} min`;
}

export function formatCountdown(style: "plain" | "words" | "short", lang: Lang, seconds: number): string {
  const total = Math.max(0, Math.ceil(seconds));
  if (style === "short") return `${total}s`;
  if (style === "words") return formatDuration(lang, total);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const pad = (v: number) => String(v).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${m}:${pad(s)}`;
}
