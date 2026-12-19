import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import { invoke } from "./tauri";

// The Rust side is replaced by a recorder the tests can program.
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => undefined }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: async () => undefined,
    startDragging: async () => undefined,
    setFocus: async () => undefined,
  }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: async () => null, save: async () => null, ask: async () => false, message: async () => undefined }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => undefined }));

afterEach(() => cleanup());
