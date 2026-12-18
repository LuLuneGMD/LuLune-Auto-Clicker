import { render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { isSnowSeason, Snow } from "../components/Snow";

const clearRect = vi.fn();
const arc = vi.fn();
let focused = true;

beforeEach(() => {
  vi.useFakeTimers();
  focused = true;
  clearRect.mockClear();
  arc.mockClear();
  vi.spyOn(document, "hasFocus").mockImplementation(() => focused);
  const context = { clearRect, setTransform() {}, beginPath() {}, arc, fill() {} };
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as never);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("snow falls from December to February only", () => {
  expect([0, 1, 11].every((m) => isSnowSeason(new Date(2026, m, 15)))).toBe(true);
  expect([2, 6, 10].some((m) => isSnowSeason(new Date(2026, m, 15)))).toBe(false);
});

test("snow draws about 20 times a second, whatever the display's refresh rate", () => {
  render(<Snow amount={5} pauseUnfocused />);
  vi.advanceTimersByTime(1000);
  expect(clearRect.mock.calls.length).toBeGreaterThan(15);
  expect(clearRect.mock.calls.length).toBeLessThanOrEqual(21);
});

test("snow leaves no timer running while the window is unfocused, and resumes", () => {
  render(<Snow amount={5} pauseUnfocused />);
  focused = false;
  window.dispatchEvent(new Event("blur"));
  clearRect.mockClear();
  vi.advanceTimersByTime(5000);
  expect(clearRect).not.toHaveBeenCalled();
  expect(vi.getTimerCount()).toBe(0);
  focused = true;
  window.dispatchEvent(new Event("focus"));
  vi.advanceTimersByTime(500);
  expect(clearRect).toHaveBeenCalled();
});

test("snow spreads over the window when it grows", () => {
  let [width, height] = [20, 80];
  vi.spyOn(HTMLCanvasElement.prototype, "clientWidth", "get").mockImplementation(() => width);
  vi.spyOn(HTMLCanvasElement.prototype, "clientHeight", "get").mockImplementation(() => height);
  render(<Snow amount={60} pauseUnfocused />);
  [width, height] = [800, 600];
  window.dispatchEvent(new Event("resize"));
  arc.mockClear();
  vi.advanceTimersByTime(60);
  const xs = arc.mock.calls.map((c) => c[0] as number);
  const ys = arc.mock.calls.map((c) => c[1] as number);
  expect(Math.max(...xs)).toBeGreaterThan(400);
  expect(Math.max(...ys)).toBeGreaterThan(300);
});
