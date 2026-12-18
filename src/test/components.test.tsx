import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { NumberInput, Segmented, Toggle } from "../components/ui";
import { store } from "../lib/store";
import { AdvancedPanel, SimplePanel } from "../panels/Clicker";
import { SettingsPage } from "../panels/Settings";
import { PointsPanel, ZonesPanel } from "../panels/Targets";
import { bootStore, calls, handle, resetTauri } from "./tauri";

const runButton = () => document.querySelector(".run-button") as HTMLButtonElement;

describe("controls", () => {
  it("toggle reports the new value", () => {
    const fn = vi.fn();
    render(<Toggle label="Sound" checked={false} onChange={fn} />);
    fireEvent.click(screen.getByRole("switch", { name: "Sound" }));
    expect(fn).toHaveBeenCalledWith(true);
  });

  it("number input clamps and commits on Enter", () => {
    const fn = vi.fn();
    render(<NumberInput label="Rate" value={10} min={1} max={500} onChange={fn} />);
    const input = screen.getByLabelText("Rate");
    act(() => input.focus());
    fireEvent.change(input, { target: { value: "9000" } });
    fireEvent.keyDown(input, { key: "Enter" });
    expect(fn).toHaveBeenCalledWith(500);
  });

  it("arrow keys step, shift steps by ten", () => {
    const fn = vi.fn();
    render(<NumberInput label="Rate" value={10} min={1} max={500} onChange={fn} />);
    const input = screen.getByLabelText("Rate");
    fireEvent.keyDown(input, { key: "ArrowUp" });
    expect(fn).toHaveBeenLastCalledWith(11);
    fireEvent.keyDown(input, { key: "ArrowDown", shiftKey: true });
    expect(fn).toHaveBeenLastCalledWith(0 + 1);
  });

  it("segmented control moves its thumb", () => {
    const fn = vi.fn();
    render(
      <Segmented
        label="Button"
        value="left"
        options={[
          { value: "left", label: "Left" },
          { value: "right", label: "Right" },
        ]}
        onChange={fn}
      />,
    );
    const group = screen.getByRole("radiogroup", { name: "Button" });
    expect(group.getAttribute("style")).toContain("--index: 0");
    fireEvent.click(screen.getByRole("radio", { name: "Right" }));
    expect(fn).toHaveBeenCalledWith("right");
  });
});

describe("pages", () => {
  beforeEach(() => {
    resetTauri();
    handle("running_apps", () => ["game.exe", "notepad.exe"]);
    handle("get_stats", () => null);
    bootStore();
  });

  it("simple bar starts a run", async () => {
    render(<SimplePanel />);
    const start = runButton();
    await act(async () => {
      fireEvent.click(start);
    });
    expect(calls.some((c) => c.cmd === "toggle_run")).toBe(true);
  });

  it("simple bar shows the stop state while running", () => {
    store.set({ run: { running: true, origin: "hotkey", zone: null, clicks: 120, elapsed: 4, paused: false, point: null } });
    render(<SimplePanel />);
    expect(runButton()).toHaveAttribute("aria-pressed", "true");
    expect(runButton().textContent).toMatch(/stop/i);
  });

  it("asks for permissions instead of failing silently", async () => {
    handle("toggle_run", () => Promise.reject("permissions"));
    render(<SimplePanel />);
    await act(async () => {
      fireEvent.click(runButton());
    });
    expect(store.get().showPermissions).toBe(true);
  });

  it("advanced, zones and points pages render", () => {
    for (const Page of [AdvancedPanel, ZonesPanel, PointsPanel]) {
      const { unmount } = render(<Page />);
      expect(document.body.textContent?.length).toBeGreaterThan(50);
      unmount();
    }
  });

  it("settings search finds an option in another section", async () => {
    render(<SettingsPage />);
    await act(async () => undefined);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "snow" } });
    expect(screen.getAllByText(/snow/i).length).toBeGreaterThan(0);
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "zzzz-nothing" } });
    expect(screen.getByText(/zzzz-nothing/)).toBeInTheDocument();
  });

  it("every settings section opens", async () => {
    render(<SettingsPage />);
    const links = screen.getAllByRole("button").filter((b) => b.className.includes("settings-link"));
    expect(links.length).toBe(10);
    for (const link of links) {
      await act(async () => {
        fireEvent.click(link);
      });
      expect(document.querySelector(".settings-title")?.textContent).toBe(link.textContent);
    }
  });
});
