import "@fontsource-variable/inter";
import "./styles/app.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { makeT, resolveLanguage } from "./i18n";
import { api } from "./lib/api";
import { whenPainted } from "./lib/painted";
import { store, toast } from "./lib/store";
import { applyTheme } from "./lib/theme";
import type { ViewContext } from "./lib/types";
import { IndicatorView } from "./views/Indicator";
import { Overlay } from "./views/Overlay";

declare global {
  interface Window {
    __CLICKER_VIEW__?: ViewContext;
  }
}

const root = createRoot(document.getElementById("root") as HTMLElement);
const view = window.__CLICKER_VIEW__;

// Right-click menus and text selection belong to web pages, not to this app.
window.addEventListener("contextmenu", (e) => {
  if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
});

if (view?.view === "overlay") {
  document.body.classList.add("transparent");
  root.render(<Overlay ctx={view} />);
} else if (view?.view === "indicator") {
  document.body.classList.add("transparent");
  root.render(<IndicatorView />);
} else {
  void start();
}

async function start() {
  const boot = await api.bootstrap();
  const settings = boot.settings;
  const page = boot.startPage ?? (settings.behavior.advancedEnabled ? settings.behavior.panel : "simple");
  applyTheme(settings.appearance, page);
  store.set({
    boot,
    settings,
    page,
    run: boot.run,
    master: boot.master,
    capabilities: boot.capabilities,
    listenerError: boot.listenerError,
    showPermissions: boot.capabilities.missingPermissions.length > 0,
  });
  root.render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  if (boot.recovered) {
    const t = makeT(resolveLanguage(settings.behavior.language));
    toast({ kind: "error", text: t("toast.recovered") }, 10000);
  }
  // Show the window once it has something to show.
  whenPainted(() => void api.appReady());
}
