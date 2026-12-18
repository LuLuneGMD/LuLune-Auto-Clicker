// Key bindings as stored by the Rust side: "Ctrl+Shift+KeyY", modifiers first
// (Ctrl, Alt, Shift, Meta), then up to three W3C key codes.

export type Os = "windows" | "macos" | "linux";

export const MODIFIERS = ["Ctrl", "Alt", "Shift", "Meta"] as const;
export type Modifier = (typeof MODIFIERS)[number];

const MODIFIER_OF_CODE: Record<string, Modifier> = {
  ControlLeft: "Ctrl",
  ControlRight: "Ctrl",
  AltLeft: "Alt",
  AltRight: "Alt",
  ShiftLeft: "Shift",
  ShiftRight: "Shift",
  MetaLeft: "Meta",
  MetaRight: "Meta",
};

const MODIFIER_ALIASES: Record<string, Modifier> = {
  ctrl: "Ctrl",
  control: "Ctrl",
  alt: "Alt",
  option: "Alt",
  shift: "Shift",
  meta: "Meta",
  cmd: "Meta",
  command: "Meta",
  win: "Meta",
  super: "Meta",
};

export const MAX_KEYS = 3;

export interface Binding {
  mods: Modifier[];
  keys: string[];
}

export function modifierOfCode(code: string): Modifier | undefined {
  return MODIFIER_OF_CODE[code];
}

export function parseBinding(text: string): Binding | null {
  const parts = text
    .split("+")
    .map((p) => p.trim())
    .filter(Boolean);
  if (parts.length === 0) return null;
  const mods = new Set<Modifier>();
  const keys: string[] = [];
  for (const part of parts) {
    const mod = MODIFIER_ALIASES[part.toLowerCase()];
    if (mod) mods.add(mod);
    else if (!keys.includes(part)) keys.push(part);
  }
  if (keys.length > MAX_KEYS) return null;
  return { mods: MODIFIERS.filter((m) => mods.has(m)), keys };
}

export function bindingToString(b: Binding): string {
  return [...MODIFIERS.filter((m) => b.mods.includes(m)), ...b.keys].join("+");
}

/**
 * Turns the set of codes held during a capture into a binding. A lone
 * modifier keeps its side ("ShiftRight"), so it can be a hotkey on its own.
 */
export function bindingFromCodes(codes: string[]): string {
  const unique = [...new Set(codes)];
  const others = unique.filter((c) => !MODIFIER_OF_CODE[c]);
  if (others.length === 0) {
    return unique.slice(0, MAX_KEYS).join("+");
  }
  const mods = new Set(unique.map((c) => MODIFIER_OF_CODE[c]).filter(Boolean) as Modifier[]);
  return bindingToString({ mods: MODIFIERS.filter((m) => mods.has(m)), keys: others.slice(0, MAX_KEYS) });
}

/** A binding that would fire on every plain left or right click. */
export function isUnsafeBinding(text: string): boolean {
  const b = parseBinding(text);
  return !!b && b.mods.length === 0 && b.keys.length === 1 && (b.keys[0] === "MouseLeft" || b.keys[0] === "MouseRight");
}

export function detectOs(): Os {
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("mac")) return "macos";
  if (ua.includes("win")) return "windows";
  return "linux";
}

const MOD_LABELS: Record<Os, Record<Modifier, string>> = {
  macos: { Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Meta: "⌘" },
  windows: { Ctrl: "Ctrl", Alt: "Alt", Shift: "Shift", Meta: "Win" },
  linux: { Ctrl: "Ctrl", Alt: "Alt", Shift: "Shift", Meta: "Super" },
};

const SIDE_LABELS: Record<string, string> = { Left: "L", Right: "R" };

const SPECIAL: Record<string, string> = {
  Space: "Space",
  Enter: "Enter",
  Escape: "Esc",
  Backspace: "⌫",
  Tab: "Tab",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  PageUp: "PgUp",
  PageDown: "PgDn",
  Delete: "Del",
  Insert: "Ins",
  Home: "Home",
  End: "End",
  CapsLock: "Caps",
  NumLock: "Num",
  ScrollLock: "Scroll",
  PrintScreen: "PrtSc",
  Pause: "Pause",
  ContextMenu: "Menu",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
  Comma: ",",
  Period: ".",
  Slash: "/",
  IntlBackslash: "<>",
  NumpadAdd: "Num +",
  NumpadSubtract: "Num -",
  NumpadMultiply: "Num *",
  NumpadDivide: "Num /",
  NumpadDecimal: "Num .",
  NumpadEnter: "Num Enter",
};

export type MouseNames = Record<"MouseLeft" | "MouseRight" | "MouseMiddle" | "MouseBack" | "MouseForward", string>;

export function keyLabel(code: string, os: Os, mouse: MouseNames): string {
  if (code in mouse) return mouse[code as keyof MouseNames];
  if (code.startsWith("Key") && code.length === 4) return code.slice(3);
  if (code.startsWith("Digit")) return code.slice(5);
  if (code.startsWith("Numpad") && /\d$/.test(code)) return `Num ${code.slice(6)}`;
  const mod = MODIFIER_OF_CODE[code];
  if (mod) {
    const side = code.endsWith("Left") ? "Left" : "Right";
    return `${MOD_LABELS[os][mod]} ${SIDE_LABELS[side]}`;
  }
  return SPECIAL[code] ?? code;
}

export function formatBinding(text: string, os: Os, mouse: MouseNames): string {
  const b = parseBinding(text);
  if (!b) return "";
  const mods = b.mods.map((m) => MOD_LABELS[os][m]);
  const keys = b.keys.map((k) => keyLabel(k, os, mouse));
  return os === "macos" && b.keys.length > 0 && b.mods.length > 0
    ? `${mods.join("")}${keys.join(" + ")}`
    : [...mods, ...keys].join(" + ");
}

/** For in-app shortcuts: does this DOM key event complete the binding? */
export function matchesEvent(text: string, e: Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): boolean {
  const b = parseBinding(text);
  if (!b || b.keys.length !== 1) return false;
  if (b.keys[0] !== e.code) return false;
  const held: Record<Modifier, boolean> = { Ctrl: e.ctrlKey, Alt: e.altKey, Shift: e.shiftKey, Meta: e.metaKey };
  return MODIFIERS.every((m) => held[m] === b.mods.includes(m));
}

const MOUSE_CODES = ["MouseLeft", "MouseMiddle", "MouseRight", "MouseBack", "MouseForward"];

export function mouseCode(button: number): string | undefined {
  return MOUSE_CODES[button];
}

/** The clicker's own output would trigger its hotkey. */
export function outputConflicts(hotkey: string, output: { kind: "mouse" | "keyboard"; button: string; key: string }): boolean {
  const b = parseBinding(hotkey);
  if (!b) return false;
  if (output.kind === "mouse") {
    const code = { left: "MouseLeft", middle: "MouseMiddle", right: "MouseRight" }[output.button];
    return !!code && b.keys.includes(code);
  }
  if (!output.key) return false;
  const mod = MODIFIER_OF_CODE[output.key];
  return b.keys.includes(output.key) || (!!mod && b.mods.includes(mod));
}
