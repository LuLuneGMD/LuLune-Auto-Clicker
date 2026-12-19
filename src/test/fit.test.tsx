import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { PAGE_WIDTH, useFittedWindow } from "../lib/fit";
import { store } from "../lib/store";
import type { Page } from "../lib/types";
import { bootStore, calls, defaultSettings, handle, resetTauri } from "./tauri";

let content = 300;
let observers: (() => void)[] = [];

function Window({ page }: { page: Page }) {
  const { ref, width, clipped } = useFittedWindow(page, store.get().settings!);
  return (
    <div ref={ref} data-testid="page" data-width={width}>
      {clipped ? "scrolls" : "fits"}
    </div>
  );
}

const asked = () => calls.filter((c) => c.cmd === "fit_window").map((c) => c.args);
const grow = async (height: number) => {
  content = height;
  await act(async () => observers.forEach((run) => run()));
};

beforeEach(() => {
  resetTauri();
  const settings = defaultSettings();
  settings.behavior.onboardingDone = true;
  bootStore(settings);
  content = 300;
  observers = [];
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(run: () => void) {
        observers.push(run);
      }
      observe() {}
      disconnect() {}
    },
  );
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    return { width: Number(this.getAttribute("data-width")), height: content } as DOMRect;
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("gives the window the size of the page, then follows its content", async () => {
  await act(async () => void render(<Window page="zones" />));
  expect(asked()).toEqual([{ width: PAGE_WIDTH.zones, height: 370 }]);
  await grow(395);
  expect(asked().at(-1)).toEqual({ width: PAGE_WIDTH.zones, height: 465 });
  await grow(395);
  expect(asked()).toHaveLength(2);
  expect(screen.getByTestId("page")).toHaveTextContent("fits");
});

it("scrolls only when the screen is too small, and narrows the page to it", async () => {
  handle("fit_window", ({ width, height }) => [Math.min(width, 800), Math.min(height, 600)]);
  await act(async () => void render(<Window page="advanced" />));
  expect(screen.getByTestId("page")).toHaveAttribute("data-width", "800");
  expect(screen.getByTestId("page")).toHaveTextContent("fits");
  await grow(900);
  expect(screen.getByTestId("page")).toHaveTextContent("scrolls");
  expect(asked().at(-1)).toEqual({ width: PAGE_WIDTH.advanced, height: 970 });
});
