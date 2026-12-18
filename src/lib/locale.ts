import { useMemo } from "react";
import { makeT, resolveLanguage, type Lang, type T } from "../i18n";
import { detectOs, formatBinding, type MouseNames, type Os } from "./keys";
import { useApp } from "./store";

export interface Locale {
  lang: Lang;
  t: T;
  os: Os;
  mouse: MouseNames;
  /** A binding as this OS writes it: "⌘⇧Y" on macOS, "Ctrl + Shift + Y" elsewhere. */
  key: (binding: string) => string;
}

export function makeLocale(lang: Lang, os: Os): Locale {
  const t = makeT(lang);
  const mouse: MouseNames = {
    MouseLeft: t("mouse.MouseLeft"),
    MouseRight: t("mouse.MouseRight"),
    MouseMiddle: t("mouse.MouseMiddle"),
    MouseBack: t("mouse.MouseBack"),
    MouseForward: t("mouse.MouseForward"),
  };
  return { lang, t, os, mouse, key: (binding) => formatBinding(binding, os, mouse) };
}

export function useLocale(): Locale {
  const language = useApp((s) => s.settings?.behavior.language ?? "auto");
  const os = useApp((s) => s.capabilities?.os) ?? detectOs();
  return useMemo(() => makeLocale(resolveLanguage(language), os), [language, os]);
}
