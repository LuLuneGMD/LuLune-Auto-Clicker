// The window takes the size of the page it shows, so nothing has to scroll
// unless the screen itself is too small.

import { useLayoutEffect, useRef, useState } from "react";
import { api } from "./api";
import { useApp } from "./store";
import type { Page, Settings } from "./types";

/** Page widths in CSS pixels at 100 % interface size. Heights follow the content. */
export const PAGE_WIDTH: Record<Page, number> = {
  simple: 940,
  advanced: 1100,
  zones: 940,
  points: 940,
  settings: 940,
};

/** Must match .titlebar and .statusbar in app.css. */
const TITLE_BAR = 40;
export const STATUS_BAR = 30;

/** Room a full-window screen (welcome, permissions) needs on a small page. */
export const DIALOG_SIZE: [number, number] = [720, 500];

export function windowSize(width: number, content: number, statusBar: boolean, banner: number, dialog: boolean): [number, number] {
  const height = TITLE_BAR + banner + content + (statusBar ? STATUS_BAR : 0);
  return dialog ? [Math.max(width, DIALOG_SIZE[0]), Math.max(height, DIALOG_SIZE[1])] : [width, height];
}

/** Sizes the window to the element given `ref`, laid out at `width`. */
export function useFittedWindow(page: Page, settings: Settings) {
  const ref = useRef<HTMLDivElement>(null);
  // Less than the page asks for when the screen is narrower.
  const [room, setRoom] = useState(Infinity);
  const [clipped, setClipped] = useState(false);
  const scale = settings.appearance.uiScale / 100;
  const statusBar = settings.appearance.statusBar.enabled;
  const banner = useApp((s) => s.bannerHeight);
  const permissions = useApp((s) => s.showPermissions && (s.capabilities?.missingPermissions.length ?? 0) > 0);
  const dialog = !settings.behavior.onboardingDone || permissions;
  const ideal = PAGE_WIDTH[page];
  const width = Math.min(ideal, room);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    let asked = "";
    const fit = () => {
      const box = el.getBoundingClientRect();
      if (box.width === 0) return;
      // Web engines disagree on whether this box includes the interface size;
      // the known width tells.
      const content = Math.ceil((box.height * width) / box.width);
      const [w, h] = windowSize(ideal, content, statusBar, banner, dialog).map((v) => Math.round(v * scale)) as [number, number];
      if (asked === `${w}x${h}`) return;
      const request = (asked = `${w}x${h}`);
      void api
        .fitWindow(w, h)
        .then((got) => {
          if (!got || asked !== request) return;
          setRoom(got[0] < w - 1 ? Math.floor(got[0] / scale) : Infinity);
          setClipped(got[1] < h - 1);
        })
        .catch(() => undefined);
    };
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    return () => {
      asked = "";
      observer.disconnect();
    };
  }, [page, width, ideal, scale, statusBar, banner, dialog]);

  return { ref, width, clipped };
}
