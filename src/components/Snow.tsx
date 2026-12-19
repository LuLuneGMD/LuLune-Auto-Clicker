// Snowfall in winter (December to February), drawn on one canvas.
//
// Like a photograph, only one distance is in focus: far flakes are dots, the
// sharp ones are crystals that turn as they fall, and the nearest are large
// and blurred. One wind carries them all, and what reaches the ground settles
// there for a while. Flakes are stamped from pictures drawn once, at 30 frames
// per second, and no timer runs while the snow is paused.

import { useEffect, useRef } from "react";

export function isSnowSeason(date = new Date()): boolean {
  const m = date.getMonth();
  return m === 11 || m === 0 || m === 1;
}

const FRAME_MS = 1000 / 30;
/** Depths, from 0 (far) to 1 (near), where crystals and then blurred flakes begin. */
const SHARP = 0.68;
const BLURRED = 0.93;
/** Points of the settled snow's outline, spread over the width. */
const COLUMNS = 48;
const DEEPEST = 6;

/** Side branches of each arm: [distance from the centre, length], as shares of the arm. */
const CRYSTALS: { plate: number; branches: [number, number][] }[] = [
  { plate: 0, branches: [[0.55, 0.36]] },
  { plate: 0.34, branches: [[0.68, 0.3]] },
  { plate: 0, branches: [[0.4, 0.34], [0.72, 0.24]] },
];
/** Crystal radii in pixels; each is drawn at its own size to stay crisp. */
const CRYSTAL_SIZES = [5.5, 7.5, 10];

interface Flake {
  /** Position as a share of the canvas, so a resize spreads the snow again. */
  x: number;
  y: number;
  /** 0 is far, 1 is near. */
  depth: number;
  look: number;
  angle: number;
  spin: number;
  phase: number;
}

function picture(size: number, paint: (ctx: CanvasRenderingContext2D, half: number) => void): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = size;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    ctx.translate(size / 2, size / 2);
    paint(ctx, size / 2);
  }
  return canvas;
}

/** A round flake, solid up to `core` (a share of its radius), then fading out. */
function dotPicture(color: string, size: number, core: number) {
  return picture(size, (ctx, half) => {
    const soft = ctx.createRadialGradient(0, 0, 0, 0, 0, half);
    soft.addColorStop(0, color);
    soft.addColorStop(core, color);
    soft.addColorStop(1, `${color}00`);
    ctx.fillStyle = soft;
    ctx.fillRect(-half, -half, half * 2, half * 2);
  });
}

function crystalPicture(color: string, size: number, shape: (typeof CRYSTALS)[number]) {
  return picture(size, (ctx, half) => {
    const arm = half - 1;
    ctx.strokeStyle = color;
    ctx.lineWidth = Math.max(1.1, half * 0.11);
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let i = 0; i < 6; i++) {
      const [c, s] = [Math.cos((i * Math.PI) / 3), Math.sin((i * Math.PI) / 3)];
      // From "along the arm, across it" to the picture's own axes.
      const at = (along: number, across: number): [number, number] => [(along * c - across * s) * arm, (along * s + across * c) * arm];
      ctx.moveTo(...at(shape.plate, 0));
      ctx.lineTo(...at(1, 0));
      for (const [from, length] of shape.branches) {
        for (const side of [-1, 1]) {
          ctx.moveTo(...at(from, 0));
          ctx.lineTo(...at(from + length * 0.5, side * length * 0.87));
        }
      }
      if (shape.plate) {
        ctx.moveTo(...at(shape.plate, 0));
        ctx.lineTo(...at(shape.plate * 0.5, shape.plate * 0.87));
      }
    }
    ctx.stroke();
  });
}

/** The pictures of one colour at one screen density. */
function drawPictures(color: string, dpr: number) {
  return {
    dpr,
    dot: dotPicture(color, 32, 0.45),
    blurred: dotPicture(color, 64, 0.1),
    crystals: CRYSTAL_SIZES.map((radius) => CRYSTALS.map((shape) => crystalPicture(color, Math.ceil(radius * 2 * dpr) + 2, shape))),
  };
}

/** Sideways speed of the air, in pixels per second: a breeze with slow gusts. */
function wind(seconds: number) {
  return 13 * Math.sin(seconds * 0.23) + 8 * Math.sin(seconds * 0.61 + 1.7);
}

export function Snow({ amount, pauseUnfocused, ground, light }: { amount: number; pauseUnfocused: boolean; ground: number; light: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const el = canvas.current;
    const ctx = el?.getContext("2d");
    if (!el || !ctx) return;
    let width = 0;
    let height = 0;
    let dpr = 1;
    const resize = () => {
      dpr = window.devicePixelRatio || 1;
      width = el.clientWidth;
      height = el.clientHeight;
      el.width = Math.round(width * dpr);
      el.height = Math.round(height * dpr);
    };
    resize();

    const color = light ? "#8ea4bd" : "#f2f6fc";
    let pictures = drawPictures(color, dpr);
    const make = (top: boolean): Flake => ({
      x: Math.random(),
      y: top ? -0.08 : Math.random(),
      depth: Math.random() ** 2.1,
      look: Math.random(),
      angle: Math.random() * Math.PI,
      spin: (Math.random() - 0.5) * 0.9,
      phase: Math.random() * Math.PI * 2,
    });
    // Far flakes first, so near ones pass in front.
    const flakes = Array.from({ length: amount }, () => make(false)).sort((a, b) => a.depth - b.depth);
    const shift = Math.random() * 6;
    const settled = Array.from({ length: COLUMNS + 1 }, (_, i) => 2 + 0.7 * Math.sin(i * 0.55 + shift) + Math.sin(i * 0.23 - shift));
    const settle = (x: number, depth: number) => {
      const middle = Math.round(x * COLUMNS);
      for (let i = middle - 2; i <= middle + 2; i++) {
        const h = settled[i];
        if (h !== undefined) settled[i] = Math.min(DEEPEST, h + (0.3 + depth) * (0.5 - Math.abs(i - middle) * 0.15));
      }
    };

    /** Draws a picture around a point given in device pixels. */
    const stamp = (image: HTMLCanvasElement, x: number, y: number, radius: number, alpha: number, angle: number) => {
      const [c, s] = [Math.cos(angle) * dpr, Math.sin(angle) * dpr];
      ctx.globalAlpha = alpha;
      ctx.setTransform(c, s, -s, c, x, y);
      ctx.drawImage(image, -radius, -radius, radius * 2, radius * 2);
    };

    let timer: ReturnType<typeof setTimeout> | undefined;
    let last = performance.now();
    const draw = () => {
      const now = performance.now();
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (pictures.dpr !== dpr) pictures = drawPictures(color, dpr);
      const breeze = wind(now / 1000);
      const floor = height - ground;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);
      for (const f of flakes) {
        f.phase += dt * (0.7 + f.depth);
        f.angle += f.spin * dt;
        f.y += ((11 + 34 * f.depth) * dt) / Math.max(1, floor);
        f.x += ((breeze * (0.35 + f.depth) + Math.sin(f.phase) * 7) * dt) / Math.max(1, width);
        if (f.x < -0.03) f.x += 1.06;
        if (f.x > 1.03) f.x -= 1.06;
        if (f.y > 1) {
          settle(f.x, f.depth);
          f.x = Math.random();
          f.y = -0.08;
        }
        const [x, y] = [f.x * width * dpr, f.y * floor * dpr];
        if (f.depth < SHARP) {
          stamp(pictures.dot, x, y, 0.8 + (f.depth / SHARP) * 1.7, 0.3 + f.depth * 0.6, 0);
        } else if (f.depth < BLURRED) {
          const size = Math.floor((CRYSTAL_SIZES.length * (f.depth - SHARP)) / (BLURRED - SHARP));
          const shapes = pictures.crystals[size];
          const crystal = shapes?.[Math.floor(f.look * shapes.length)];
          if (crystal) stamp(crystal, x, y, crystal.width / 2 / dpr, 0.5 + size * 0.08, f.angle);
        } else {
          stamp(pictures.blurred, x, y, 14 + f.look * 14, 0.12, 0);
        }
      }

      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.globalAlpha = 0.85;
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.moveTo(0, floor);
      let [px, py] = [0, floor - (settled[0] ?? 0)];
      ctx.lineTo(px, py);
      settled.forEach((h, i) => {
        settled[i] = Math.max(0.6, h - h * 0.012 * dt);
        const [x, y] = [(i / COLUMNS) * width, floor - h];
        ctx.quadraticCurveTo(px, py, (px + x) / 2, (py + y) / 2);
        [px, py] = [x, y];
      });
      ctx.lineTo(width, py);
      ctx.lineTo(width, floor);
      ctx.fill();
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
  }, [amount, pauseUnfocused, ground, light]);

  return <canvas ref={canvas} className="snow" aria-hidden="true" />;
}
