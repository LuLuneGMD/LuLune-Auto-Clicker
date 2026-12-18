/**
 * Calls `done` once, after the next frame is painted.
 *
 * Browsers paint nothing in a hidden window: WebKit (macOS, Linux) then never
 * runs animation frames, and the main window stays hidden until `done` says it
 * has content. The timeout covers that case.
 */
export function whenPainted(done: () => void, timeoutMs = 100): void {
  let called = false;
  const once = () => {
    if (called) return;
    called = true;
    clearTimeout(timer);
    done();
  };
  const timer = setTimeout(once, timeoutMs);
  requestAnimationFrame(() => requestAnimationFrame(once));
}
