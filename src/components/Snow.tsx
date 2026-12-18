// Light snowfall in winter (December to February), drawn on one canvas.
// Slow flakes look the same at 20 frames per second as at 144, for a fraction
// of the cost, and no timer is left running while the snow is paused.

import { useEffect, useRef } from "react";

export function isSnowSeason(date = new Date()): boolean {
  const m = date.getMonth();
  return m === 11 || m === 0 || m === 1;
}

const FRAME_MS = 1000 / 20;

interface Flake {
  /** Position as a share of the canvas, so a resize spreads the snow again. */
  x: number;
  y: number;
  r: number;
  speed: number;
  drift: number;
  phase: number;
}

export function Snow({ amount, pauseUnfocused }: { amount: number; pauseUnfocused: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const el = canvas.current;
    const ctx = el?.getContext("2d");
    if (!el || !ctx) return;
    let width = 0;
    let height = 0;
    const resize = () => {
      const dpr = window.devicePixelRatio || 1;
      width = el.clientWidth;
      height = el.clientHeight;
      el.width = Math.round(width * dpr);
      el.height = Math.round(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();
    const make = (top: boolean): Flake => ({
      x: Math.random(),
      y: top ? -0.02 : Math.random(),
      r: 0.8 + Math.random() * 1.8,
      speed: 12 + Math.random() * 26,
      drift: 6 + Math.random() * 14,
      phase: Math.random() * Math.PI * 2,
    });
    const flakes = Array.from({ length: amount }, () => make(false));
    const color = getComputedStyle(document.documentElement).getPropertyValue("--text").trim() || "#ffffff";
    let timer: ReturnType<typeof setTimeout> | undefined;
    let last = performance.now();

    const draw = () => {
      const now = performance.now();
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      ctx.clearRect(0, 0, width, height);
      ctx.fillStyle = color;
      for (const f of flakes) {
        f.y += (f.speed * dt) / Math.max(1, height);
        f.phase += dt;
        const x = f.x * width + Math.sin(f.phase) * f.drift;
        if (f.y > 1.02) Object.assign(f, make(true));
        ctx.globalAlpha = 0.35 + f.r * 0.15;
        ctx.beginPath();
        ctx.arc(x, f.y * height, f.r, 0, Math.PI * 2);
        ctx.fill();
      }
      timer = setTimeout(draw, FRAME_MS);
    };
    // Runs or stops to match the window's state.
    const sync = () => {
      const active = !document.hidden && (!pauseUnfocused || document.hasFocus());
      if (active && timer === undefined) {
        last = performance.now();
        draw();
      } else if (!active && timer !== undefined) {
        clearTimeout(timer);
        timer = undefined;
      }
    };
    sync();
    window.addEventListener("resize", resize);
    window.addEventListener("focus", sync);
    window.addEventListener("blur", sync);
    document.addEventListener("visibilitychange", sync);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("resize", resize);
      window.removeEventListener("focus", sync);
      window.removeEventListener("blur", sync);
      document.removeEventListener("visibilitychange", sync);
    };
  }, [amount, pauseUnfocused]);

  return <canvas ref={canvas} className="snow" aria-hidden="true" />;
}
