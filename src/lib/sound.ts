// Sounds: built-in ones are synthesized (no audio files to ship), custom ones
// are files the user picked, read once through Rust and cached.

import { api } from "./api";
import type { SoundSlot, Sounds } from "./types";

export const BUILTIN = ["rise", "fall", "tick", "pop", "chime", "blip"] as const;
export type Builtin = (typeof BUILTIN)[number];

let ctx: AudioContext | null = null;
const files = new Map<string, Promise<AudioBuffer | null>>();

function audio(): AudioContext | null {
  if (typeof AudioContext === "undefined") return null;
  ctx ??= new AudioContext();
  if (ctx.state === "suspended") void ctx.resume();
  return ctx;
}

function tone(c: AudioContext, out: AudioNode, at: number, freq: number, to: number, length: number, type: OscillatorType, level: number) {
  const osc = c.createOscillator();
  const gain = c.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, at);
  osc.frequency.exponentialRampToValueAtTime(to, at + length);
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.exponentialRampToValueAtTime(level, at + 0.006);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  osc.connect(gain).connect(out);
  osc.start(at);
  osc.stop(at + length + 0.02);
}

function noise(c: AudioContext, out: AudioNode, at: number, length: number, level: number, cutoff: number) {
  const frames = Math.max(1, Math.floor(c.sampleRate * length));
  const buffer = c.createBuffer(1, frames, c.sampleRate);
  const data = buffer.getChannelData(0);
  for (let i = 0; i < frames; i++) data[i] = (Math.random() * 2 - 1) * (1 - i / frames) ** 3;
  const src = c.createBufferSource();
  const filter = c.createBiquadFilter();
  const gain = c.createGain();
  filter.type = "highpass";
  filter.frequency.value = cutoff;
  gain.gain.value = level;
  src.buffer = buffer;
  src.connect(filter).connect(gain).connect(out);
  src.start(at);
}

function playBuiltin(c: AudioContext, out: AudioNode, name: Builtin, at: number) {
  switch (name) {
    case "rise":
      tone(c, out, at, 520, 700, 0.09, "sine", 0.5);
      tone(c, out, at + 0.08, 780, 1040, 0.12, "sine", 0.45);
      break;
    case "fall":
      tone(c, out, at, 760, 600, 0.09, "sine", 0.5);
      tone(c, out, at + 0.08, 520, 380, 0.14, "sine", 0.45);
      break;
    case "tick":
      noise(c, out, at, 0.018, 0.55, 2400);
      break;
    case "pop":
      tone(c, out, at, 900, 220, 0.07, "triangle", 0.6);
      break;
    case "chime":
      tone(c, out, at, 1320, 1318, 0.5, "sine", 0.28);
      tone(c, out, at, 1980, 1975, 0.35, "sine", 0.12);
      break;
    case "blip":
      tone(c, out, at, 1250, 1250, 0.045, "square", 0.12);
      break;
  }
}

function loadFile(c: AudioContext, path: string): Promise<AudioBuffer | null> {
  let cached = files.get(path);
  if (!cached) {
    cached = api
      .readUserFile(path)
      .then((bytes) => c.decodeAudioData(bytes))
      .catch(() => null);
    files.set(path, cached);
  }
  return cached;
}

export function isBuiltin(source: string): source is `builtin:${Builtin}` {
  return source.startsWith("builtin:") && (BUILTIN as readonly string[]).includes(source.slice(8));
}

/** Plays one slot now (or `delay` seconds from now). */
export async function playSlot(slot: SoundSlot, sounds: Pick<Sounds, "muted" | "volume">, delay = 0, force = false) {
  if (sounds.muted || (!slot.enabled && !force)) return;
  const c = audio();
  if (!c) return;
  const gain = c.createGain();
  gain.gain.value = (sounds.volume / 100) * (slot.volume / 100);
  gain.connect(c.destination);
  const at = c.currentTime + delay;
  if (isBuiltin(slot.source)) {
    playBuiltin(c, gain, slot.source.slice(8) as Builtin, at);
    return;
  }
  if (!slot.source) return;
  const buffer = await loadFile(c, slot.source);
  if (!buffer) return;
  const start = Math.min(buffer.duration, slot.trimStartMs / 1000);
  const length = Math.max(0.01, buffer.duration - start - slot.trimEndMs / 1000);
  const src = c.createBufferSource();
  src.buffer = buffer;
  src.connect(gain);
  src.start(at, start, length);
}

/**
 * Click sounds follow the 10 Hz status updates: the clicks since the last
 * update are spread over the next 100 ms.
 */
export function playClicks(count: number, slot: SoundSlot, sounds: Sounds, cps: number) {
  if (count <= 0 || !slot.enabled || sounds.muted) return;
  if (cps > 20 && !sounds.clickFast) return;
  const n = Math.min(count, 25);
  for (let i = 0; i < n; i++) void playSlot(slot, sounds, (i / n) * 0.1);
}

export function soundLabelKey(source: string): string | null {
  return isBuiltin(source) ? `sounds.builtin.${source.slice(8)}` : null;
}
