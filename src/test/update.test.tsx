import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { BANNER_HEIGHT, UpdateBanner } from "../components/Dialogs";
import { store } from "../lib/store";
import { bootStore, resetTauri } from "./tauri";

vi.mock("@tauri-apps/plugin-updater", () => ({ check: async () => ({ version: "9.9.9", body: "" }) }));

beforeEach(() => {
  resetTauri();
  const boot = bootStore();
  store.set({ boot: { ...boot, brand: { ...boot.brand, updater: true } }, bannerHeight: 0 });
});

it("asks for room while the update banner is shown", async () => {
  vi.useFakeTimers();
  render(<UpdateBanner />);
  expect(store.get().bannerHeight).toBe(0);
  await act(() => vi.advanceTimersByTimeAsync(4100));
  vi.useRealTimers();
  expect(await screen.findByRole("status")).toHaveTextContent("9.9.9");
  expect(store.get().bannerHeight).toBe(BANNER_HEIGHT);
  fireEvent.click(screen.getByText("Later"));
  expect(store.get().bannerHeight).toBe(0);
});
