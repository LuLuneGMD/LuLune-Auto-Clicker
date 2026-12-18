import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { whenPainted } from "../lib/painted";

beforeEach(() => void vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

test("waits for two frames, then calls back once", () => {
  const frames: FrameRequestCallback[] = [];
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => frames.push(cb));
  const done = vi.fn();
  whenPainted(done);
  frames.shift()?.(0);
  expect(done).not.toHaveBeenCalled();
  frames.shift()?.(16);
  expect(done).toHaveBeenCalledTimes(1);
  vi.advanceTimersByTime(1000);
  expect(done).toHaveBeenCalledTimes(1);
});

test("still calls back when the hidden window never paints", () => {
  vi.spyOn(window, "requestAnimationFrame").mockReturnValue(1);
  const done = vi.fn();
  whenPainted(done);
  vi.advanceTimersByTime(150);
  expect(done).toHaveBeenCalledTimes(1);
});
