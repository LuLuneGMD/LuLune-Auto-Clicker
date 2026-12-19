import { render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { isSnowSeason, Snow } from "../components/Snow";

const clearRect = vi.fn();
const setTransform = vi.fn();
let focused = true;

beforeEach(() => {
  vi.useFakeTimers();
  focused = true;
  clearRect.mockClear();
  setTransform.mockClear();
  vi.spyOn(document, "hasFocus").mockImplementation(() => focused);
  const nothing = () => undefined;
  const context = Object.fromEntries(["translate", "beginPath", "moveTo", "lineTo", "quadraticCurveTo", "stroke", "fill", "fillRect", "drawImage"].map((k) => [k, nothing]));
  Object.assign(context, { clearRect, setTransform, createRadialGradient: () => ({ addColorStop: nothing }) });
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

test("snow draws about 30 times a second, whatever the display's refresh rate", () => {
  render(<Snow amount={5} pauseUnfocused ground={30} light={false} />);
  vi.advanceTimersByTime(1000);
  expect(clearRect.mock.calls.length).toBeGreaterThan(25);
  expect(clearRect.mock.calls.length).toBeLessThanOrEqual(32);
});

test("snow leaves no timer running while the window is unfocused, and resumes", () => {
  render(<Snow amount={5} pauseUnfocused ground={30} light={false} />);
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
  render(<Snow amount={60} pauseUnfocused ground={30} light={false} />);
  [width, height] = [800, 600];
  window.dispatchEvent(new Event("resize"));
  setTransform.mockClear();
  vi.advanceTimersByTime(60);
  const xs = setTransform.mock.calls.map((c) => c[4] as number);
  const ys = setTransform.mock.calls.map((c) => c[5] as number);
  expect(Math.max(...xs)).toBeGreaterThan(400);
  expect(Math.max(...ys)).toBeGreaterThan(300);
});
