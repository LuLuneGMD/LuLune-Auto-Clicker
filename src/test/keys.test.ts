import { describe, expect, it } from "vitest";
import {
  bindingFromCodes,
  bindingToString,
  formatBinding,
  isUnsafeBinding,
  matchesEvent,
  outputConflicts,
  parseBinding,
} from "../lib/keys";

const mouse = { MouseLeft: "Left click", MouseRight: "Right click", MouseMiddle: "Middle click", MouseBack: "Back", MouseForward: "Forward" };

describe("bindings", () => {
  it("round-trips and orders modifiers", () => {
    const b = parseBinding("shift+ctrl+KeyY");
    expect(b).toEqual({ mods: ["Ctrl", "Shift"], keys: ["KeyY"] });
    expect(bindingToString(b!)).toBe("Ctrl+Shift+KeyY");
  });

  it("accepts platform aliases", () => {
    expect(parseBinding("cmd+option+KeyK")).toEqual({ mods: ["Alt", "Meta"], keys: ["KeyK"] });
  });

  it("refuses more than three keys", () => {
    expect(parseBinding("KeyA+KeyB+KeyC+KeyD")).toBeNull();
    expect(parseBinding("")).toBeNull();
  });

  it("builds a binding from held codes", () => {
    expect(bindingFromCodes(["ShiftLeft", "ControlRight", "F6"])).toBe("Ctrl+Shift+F6");
    // A lone modifier keeps its side so it stays a real key.
    expect(bindingFromCodes(["AltRight"])).toBe("AltRight");
  });

  it("flags plain left or right click as unsafe", () => {
    expect(isUnsafeBinding("MouseLeft")).toBe(true);
    expect(isUnsafeBinding("MouseRight")).toBe(true);
    expect(isUnsafeBinding("Ctrl+MouseLeft")).toBe(false);
    expect(isUnsafeBinding("MouseBack")).toBe(false);
  });

  it("shows symbols on macOS and words elsewhere", () => {
    expect(formatBinding("Ctrl+Alt+Shift+Meta+KeyS", "macos", mouse)).toBe("⌃⌥⇧⌘S");
    expect(formatBinding("Ctrl+Meta+KeyS", "windows", mouse)).toBe("Ctrl + Win + S");
    expect(formatBinding("Meta+KeyS", "linux", mouse)).toBe("Super + S");
    expect(formatBinding("MouseBack", "windows", mouse)).toBe("Back");
  });

  it("matches DOM events exactly", () => {
    const e = { code: "KeyZ", ctrlKey: true, altKey: false, shiftKey: false, metaKey: false };
    expect(matchesEvent("Ctrl+KeyZ", e)).toBe(true);
    expect(matchesEvent("Ctrl+Shift+KeyZ", e)).toBe(false);
    expect(matchesEvent("KeyZ", e)).toBe(false);
  });

  it("warns when the output would press the hotkey", () => {
    expect(outputConflicts("MouseLeft", { kind: "mouse", button: "left", key: "" })).toBe(true);
    expect(outputConflicts("F6", { kind: "mouse", button: "left", key: "" })).toBe(false);
    expect(outputConflicts("Ctrl+KeyA", { kind: "keyboard", button: "left", key: "ControlLeft" })).toBe(true);
    expect(outputConflicts("F6", { kind: "keyboard", button: "left", key: "F6" })).toBe(true);
  });
});
