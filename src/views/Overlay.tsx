// The transparent full-desktop window: a short preview of the safety areas,
// or the tools to draw a zone and pick click points.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, on } from "../lib/api";
import { makeLocale } from "../lib/locale";
import { resolveLanguage } from "../i18n";
import { applyTheme } from "../lib/theme";
import type { OverlayContext, Rect, Settings } from "../lib/types";

const PREVIEW_HOLD_MS = 1600;

interface Strip {
  x: number;
  y: number;
  width: number;
  height: number;
}

function touches(a: Rect, b: Rect, side: "top" | "bottom" | "left" | "right"): boolean {
  const hOverlap = a.x < b.x + b.width && b.x < a.x + a.width;
  const vOverlap = a.y < b.y + b.height && b.y < a.y + a.height;
  switch (side) {
    case "top":
      return hOverlap && b.y + b.height === a.y;
    case "bottom":
      return hOverlap && b.y === a.y + a.height;
    case "left":
      return vOverlap && b.x + b.width === a.x;
    case "right":
      return vOverlap && b.x === a.x + a.width;
  }
}

/** Safety strips and squares, in platform coordinates (shared borders skipped). */
export function safetyShapes(settings: Settings, monitors: Rect[]): { edges: Strip[]; corners: Strip[] } {
  const edges: Strip[] = [];
  const corners: Strip[] = [];
  const f = settings.failsafe;
  for (const m of monitors) {
    const others = monitors.filter((o) => o !== m);
    const shared = (side: "top" | "bottom" | "left" | "right") => others.some((o) => touches(m, o, side));
    if (f.edgesEnabled) {
      const e = f.edges;
      if (e.top > 0 && !shared("top")) edges.push({ x: m.x, y: m.y, width: m.width, height: e.top });
      if (e.bottom > 0 && !shared("bottom")) edges.push({ x: m.x, y: m.y + m.height - e.bottom, width: m.width, height: e.bottom });
      if (e.left > 0 && !shared("left")) edges.push({ x: m.x, y: m.y, width: e.left, height: m.height });
      if (e.right > 0 && !shared("right")) edges.push({ x: m.x + m.width - e.right, y: m.y, width: e.right, height: m.height });
    }
    if (f.cornersEnabled) {
      const c = f.corners;
      const add = (size: number, x: number, y: number, a: "top" | "bottom", b: "left" | "right") => {
        if (size > 0 && !shared(a) && !shared(b)) corners.push({ x, y, width: size, height: size });
      };
      add(c.topLeft, m.x, m.y, "top", "left");
      add(c.topRight, m.x + m.width - c.topRight, m.y, "top", "right");
      add(c.bottomLeft, m.x, m.y + m.height - c.bottomLeft, "bottom", "left");
      add(c.bottomRight, m.x + m.width - c.bottomRight, m.y + m.height - c.bottomRight, "bottom", "right");
    }
  }
  return { edges, corners };
}

export function Overlay({ ctx }: { ctx: OverlayContext }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [visible, setVisible] = useState(false);
  const [drag, setDrag] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(null);
  const [added, setAdded] = useState(0);
  const [cursor, setCursor] = useState<{ x: number; y: number } | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const k = ctx.logical ? 1 : window.devicePixelRatio || 1;
  const [ox, oy] = ctx.origin;
  const css = useCallback((r: Strip) => ({ x: (r.x - ox) / k, y: (r.y - oy) / k, width: r.width / k, height: r.height / k }), [ox, oy, k]);
  const toPlatform = useCallback((x: number, y: number) => ({ x: Math.round(ox + x * k), y: Math.round(oy + y * k) }), [ox, oy, k]);

  const close = useCallback(() => void api.overlayClose(), []);

  useEffect(() => {
    void api.bootstrap().then((boot) => {
      setSettings(boot.settings);
      applyTheme(boot.settings.appearance, "simple");
      document.documentElement.style.setProperty("zoom", "1");
      requestAnimationFrame(() => setVisible(true));
    });
    const subs = [on("settings-changed", ({ settings }) => setSettings(settings))];
    return () => subs.forEach((p) => void p.then((u) => u()));
  }, []);

  // Preview: fade out after a moment; a new change restarts the clock.
  useEffect(() => {
    if (ctx.mode !== "preview" || !settings) return;
    const schedule = () => {
      clearTimeout(timer.current);
      setVisible(true);
      timer.current = setTimeout(() => {
        setVisible(false);
        timer.current = setTimeout(close, 400);
      }, PREVIEW_HOLD_MS);
    };
    schedule();
    const sub = on("overlay-refresh", schedule);
    return () => {
      clearTimeout(timer.current);
      void sub.then((u) => u());
    };
  }, [ctx.mode, settings !== null, close]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" || e.key === "Enter") close();
    };
    window.addEventListener("keydown", onKey);
    // Escape must work even if another window kept the keyboard.
    const global = on("capture-input", ({ key, down }) => {
      if (down && key === "Escape") close();
    });
    return () => {
      window.removeEventListener("keydown", onKey);
      void global.then((off) => off());
    };
  }, [close]);

  const shapes = useMemo(() => (settings ? safetyShapes(settings, ctx.monitors) : { edges: [], corners: [] }), [settings, ctx.monitors]);
  if (!settings) return null;
  const locale = makeLocale(resolveLanguage(settings.behavior.language), navigator.userAgent.includes("Mac") ? "macos" : "windows");
  const { t } = locale;
  const interactive = ctx.mode !== "preview";
  const zones = settings.zones.list.filter((z) => z.id !== ctx.zoneId);

  const rect = drag && {
    x: Math.min(drag.x0, drag.x1),
    y: Math.min(drag.y0, drag.y1),
    width: Math.abs(drag.x1 - drag.x0),
    height: Math.abs(drag.y1 - drag.y0),
  };

  return (
    <div
      className={`overlay mode-${ctx.mode}${visible ? " visible" : ""}`}
      onContextMenu={(e) => {
        e.preventDefault();
        if (ctx.mode === "points") close();
      }}
      onPointerMove={(e) => {
        if (!interactive) return;
        setCursor({ x: e.clientX, y: e.clientY });
        if (drag) setDrag({ ...drag, x1: e.clientX, y1: e.clientY });
      }}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        if (ctx.mode === "zone") {
          (e.target as HTMLElement).setPointerCapture?.(e.pointerId);
          setDrag({ x0: e.clientX, y0: e.clientY, x1: e.clientX, y1: e.clientY });
        } else if (ctx.mode === "points") {
          const p = toPlatform(e.clientX, e.clientY);
          setAdded((n) => n + 1);
          void api.overlayPoint(p.x, p.y);
        }
      }}
      onPointerUp={async () => {
        if (ctx.mode !== "zone" || !rect) return;
        setDrag(null);
        if (rect.width < 4 || rect.height < 4) return;
        const a = toPlatform(rect.x, rect.y);
        const b = toPlatform(rect.x + rect.width, rect.y + rect.height);
        await api.overlayZone({ x: a.x, y: a.y, width: b.x - a.x, height: b.y - a.y }, ctx.zoneId);
        close();
      }}
    >
      <svg className="overlay-svg" width="100%" height="100%">
        {shapes.edges.map((s, i) => {
          const r = css(s);
          return <rect key={`e${i}`} className="shape edge" {...r} />;
        })}
        {shapes.corners.map((s, i) => {
          const r = css(s);
          return <rect key={`c${i}`} className="shape corner" {...r} />;
        })}
        {settings.zones.enabled || interactive
          ? zones.map((z, i) => {
              const r = css(z);
              return (
                <g key={z.id || i} className={`zone zone-${z.action}${z.enabled ? "" : " off"}`}>
                  <rect className="shape" {...r} rx={6} />
                  <text x={r.x + 8} y={r.y + 18}>
                    {z.name || t("zones.unnamed", { n: settings.zones.list.indexOf(z) + 1 })}
                  </text>
                </g>
              );
            })
          : null}
        {(settings.points.enabled || ctx.mode === "points") &&
          settings.points.list.map((p, i) => {
            const c = css({ x: p.x, y: p.y, width: p.radius, height: 0 });
            return (
              <g key={p.id || i} className="point">
                {p.radius > 0 && <circle className="spread" cx={c.x} cy={c.y} r={c.width} />}
                <circle className="dot" cx={c.x} cy={c.y} r={11} />
                <text x={c.x} y={c.y + 4} textAnchor="middle">
                  {i + 1}
                </text>
              </g>
            );
          })}
        {rect && <rect className="shape drawing" {...rect} rx={6} />}
      </svg>
      {interactive && cursor && (
        <>
          <div className="crosshair-h" style={{ top: cursor.y }} />
          <div className="crosshair-v" style={{ left: cursor.x }} />
          <div className="cursor-coords" style={{ left: cursor.x + 14, top: cursor.y + 14 }}>
            {(() => {
              const p = toPlatform(cursor.x, cursor.y);
              return rect ? `${Math.round(rect.width * k)} × ${Math.round(rect.height * k)}` : `${p.x}, ${p.y}`;
            })()}
          </div>
        </>
      )}
      {interactive && (
        <div className="overlay-hint">
          {ctx.mode === "zone" ? t("overlay.zoneHint") : t("overlay.pointsHint")}
          {ctx.mode === "points" && added > 0 && <span className="badge ok">{t("overlay.added", { n: added })}</span>}
        </div>
      )}
    </div>
  );
}
