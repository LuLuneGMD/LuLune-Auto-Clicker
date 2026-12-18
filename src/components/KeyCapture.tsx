// Records a binding. Keys come from the global hook (so mouse side buttons,
// Print Screen and the like work) and from the page itself (so capture still
// works when global hooks are unavailable). Both feed one set of held keys.

import { useEffect, useRef, useState } from "react";
import { api, on } from "../lib/api";
import { bindingFromCodes, isUnsafeBinding, modifierOfCode, mouseCode } from "../lib/keys";
import { useLocale } from "../lib/locale";
import { Icon } from "./Icon";

let activeCancel: (() => void) | null = null;

export function KeyCapture({
  value,
  onChange,
  single = false,
  allowMouse = true,
  placeholder,
  label,
  compact,
}: {
  value: string;
  onChange: (binding: string) => void;
  /** One key, no combination (the key the clicker presses). */
  single?: boolean;
  allowMouse?: boolean;
  placeholder?: string;
  label: string;
  compact?: boolean;
}) {
  const { t, key } = useLocale();
  const [capturing, setCapturing] = useState(false);
  const [preview, setPreview] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  const held = useRef(new Set<string>());
  const seen = useRef<string[]>([]);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;

  useEffect(() => {
    if (!capturing) return;
    held.current.clear();
    seen.current = [];
    setPreview([]);
    setError(null);
    let done = false;

    const finish = (binding: string | null) => {
      if (done) return;
      done = true;
      setCapturing(false);
      if (binding === null) return;
      if (isUnsafeBinding(binding) && !single) {
        setError(t("hotkey.unsafe"));
        return;
      }
      onChangeRef.current(binding);
    };

    const press = (code: string, down: boolean) => {
      if (done) return;
      if (code.startsWith("Mouse") && !allowMouse) return;
      if (down) {
        if (code === "Escape" && seen.current.length === 0) return finish(null);
        if (single) {
          if (!modifierOfCode(code) || seen.current.length === 0) seen.current = [code];
        } else if (!seen.current.includes(code)) {
          seen.current.push(code);
        }
        held.current.add(code);
        setPreview([...seen.current]);
      } else {
        held.current.delete(code);
        if (held.current.size === 0 && seen.current.length > 0) {
          finish(single ? (seen.current[seen.current.length - 1] ?? null) : bindingFromCodes(seen.current));
        }
      }
    };

    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.repeat) return;
      press(e.code, e.type === "keydown");
    };
    const onMouse = (e: MouseEvent) => {
      const code = mouseCode(e.button);
      if (!code) return;
      e.preventDefault();
      press(code, e.type === "mousedown");
    };
    const onBlur = () => {
      // Focus left the window: only the global hook can still see keys.
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    window.addEventListener("mousedown", onMouse, true);
    window.addEventListener("mouseup", onMouse, true);
    window.addEventListener("blur", onBlur);
    const unlisten = on("capture-input", ({ key: code, down }) => press(code, down));
    void api.setCapturing(true);

    activeCancel?.();
    activeCancel = () => finish(null);
    const timeout = setTimeout(() => finish(null), 15000);

    return () => {
      done = true;
      clearTimeout(timeout);
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
      window.removeEventListener("mousedown", onMouse, true);
      window.removeEventListener("mouseup", onMouse, true);
      window.removeEventListener("blur", onBlur);
      void unlisten.then((u) => u());
      void api.setCapturing(false);
      if (activeCancel) activeCancel = null;
    };
  }, [capturing, single, allowMouse, t]);

  const shown = capturing
    ? preview.length
      ? key(single ? (preview[preview.length - 1] ?? "") : bindingFromCodes(preview))
      : t("hotkey.capture")
    : value
      ? key(value)
      : (placeholder ?? t("hotkey.set"));

  return (
    <div className={`key-capture${compact ? " compact" : ""}`}>
      <button
        type="button"
        className={`key-button${capturing ? " capturing" : ""}${value ? "" : " empty"}`}
        aria-label={label}
        title={capturing ? t("hotkey.captureHint") : label}
        onClick={() => setCapturing((c) => !c)}
      >
        <Icon name={value && !capturing ? "keyboard" : "crosshair"} size={15} />
        <span>{shown}</span>
      </button>
      {value && !capturing && (
        <button type="button" className="key-clear" title={t("common.clear")} aria-label={t("common.clear")} onClick={() => onChange("")}>
          <Icon name="close" size={13} />
        </button>
      )}
      {error && <span className="warning-text">{error}</span>}
    </div>
  );
}
