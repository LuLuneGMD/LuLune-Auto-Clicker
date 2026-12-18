// Form controls shared by every page.

import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Icon, type IconName } from "./Icon";

export function Toggle({
  checked,
  onChange,
  label,
  disabled,
}: {
  checked: boolean;
  onChange: (value: boolean) => void;
  label?: string;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className={`toggle${checked ? " on" : ""}`}
      onClick={() => onChange(!checked)}
    >
      <span className="knob" />
    </button>
  );
}

export interface Choice<V extends string> {
  value: V;
  label: string;
  icon?: IconName;
}

export function Segmented<V extends string>({
  value,
  options,
  onChange,
  label,
  size = "md",
  disabled,
}: {
  value: V;
  options: Choice<V>[];
  onChange: (value: V) => void;
  label?: string;
  size?: "sm" | "md";
  disabled?: boolean;
}) {
  const index = Math.max(0, options.findIndex((o) => o.value === value));
  return (
    <div
      className={`segmented ${size}`}
      role="radiogroup"
      aria-label={label}
      aria-disabled={disabled}
      style={{ "--count": options.length, "--index": index } as React.CSSProperties}
    >
      <span className="thumb" aria-hidden="true" />
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          disabled={disabled}
          className={o.value === value ? "active" : ""}
          onClick={() => onChange(o.value)}
        >
          {o.icon && <Icon name={o.icon} size={15} />}
          <span>{o.label}</span>
        </button>
      ))}
    </div>
  );
}

function clamp(v: number, min: number, max: number) {
  return Math.min(max, Math.max(min, v));
}

export function NumberInput({
  value,
  onChange,
  min,
  max,
  step = 1,
  decimals = 0,
  suffix,
  label,
  width,
  disabled,
}: {
  value: number;
  onChange: (value: number) => void;
  min: number;
  max: number;
  step?: number;
  decimals?: number;
  suffix?: string;
  label?: string;
  width?: number;
  disabled?: boolean;
}) {
  const format = (v: number) => (Number.isFinite(v) ? String(Number(v.toFixed(decimals))) : "");
  const [text, setText] = useState(format(value));
  const focused = useRef(false);
  useEffect(() => {
    if (!focused.current) setText(format(value));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [value, decimals]);

  const commit = (raw: string) => {
    const parsed = Number(raw.replace(",", ".").replace(/\s/g, ""));
    if (raw.trim() === "" || !Number.isFinite(parsed)) {
      setText(format(value));
      return;
    }
    const next = clamp(Number(parsed.toFixed(decimals)), min, max);
    setText(format(next));
    if (next !== value) onChange(next);
  };

  return (
    <label className="number" style={width ? { width } : undefined}>
      <input
        type="text"
        inputMode="decimal"
        aria-label={label}
        disabled={disabled}
        value={text}
        onFocus={(e) => {
          focused.current = true;
          e.currentTarget.select();
        }}
        onChange={(e) => setText(e.target.value)}
        onBlur={(e) => {
          focused.current = false;
          commit(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") (e.target as HTMLInputElement).blur();
          if (e.key === "ArrowUp" || e.key === "ArrowDown") {
            e.preventDefault();
            const factor = e.shiftKey ? 10 : 1;
            const next = clamp(value + (e.key === "ArrowUp" ? step : -step) * factor, min, max);
            setText(format(next));
            onChange(Number(next.toFixed(decimals)));
          }
        }}
      />
      {suffix && <span className="suffix">{suffix}</span>}
    </label>
  );
}

export function Slider({
  value,
  onChange,
  min,
  max,
  step = 1,
  label,
  format,
  disabled,
}: {
  value: number;
  onChange: (value: number) => void;
  min: number;
  max: number;
  step?: number;
  label?: string;
  format?: (v: number) => string;
  disabled?: boolean;
}) {
  const pct = ((value - min) / (max - min)) * 100;
  return (
    <div className="slider">
      <input
        type="range"
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={value}
        disabled={disabled}
        style={{ "--pct": `${pct}%` } as React.CSSProperties}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <output>{format ? format(value) : value}</output>
    </div>
  );
}

export function Select<V extends string>({
  value,
  options,
  onChange,
  label,
  disabled,
}: {
  value: V;
  options: Choice<V>[];
  onChange: (value: V) => void;
  label?: string;
  disabled?: boolean;
}) {
  return (
    <span className="select">
      <select aria-label={label} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value as V)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </span>
  );
}

export function Button({
  children,
  onClick,
  icon,
  kind = "secondary",
  disabled,
  title,
  size = "md",
  type = "button",
}: {
  children?: ReactNode;
  onClick?: () => void;
  icon?: IconName;
  kind?: "primary" | "secondary" | "ghost" | "danger";
  disabled?: boolean;
  title?: string;
  size?: "sm" | "md";
  type?: "button" | "submit";
}) {
  return (
    <button type={type} className={`btn ${kind} ${size}`} onClick={onClick} disabled={disabled} title={title} aria-label={children ? undefined : title}>
      {icon && <Icon name={icon} size={size === "sm" ? 15 : 17} />}
      {children && <span>{children}</span>}
    </button>
  );
}

export function IconButton({
  icon,
  title,
  onClick,
  active,
  disabled,
  className = "",
}: {
  icon: IconName;
  title: string;
  onClick: () => void;
  active?: boolean;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <button type="button" className={`icon-btn${active ? " active" : ""} ${className}`} title={title} aria-label={title} onClick={onClick} disabled={disabled}>
      <Icon name={icon} size={17} />
    </button>
  );
}

export function Card({
  title,
  icon,
  children,
  aside,
  className = "",
  muted,
}: {
  title?: string;
  icon?: IconName;
  children: ReactNode;
  aside?: ReactNode;
  className?: string;
  muted?: boolean;
}) {
  return (
    <section className={`card ${className}${muted ? " muted" : ""}`}>
      {(title || aside) && (
        <header>
          {icon && <Icon name={icon} size={16} />}
          {title && <h3>{title}</h3>}
          {aside && <div className="aside">{aside}</div>}
        </header>
      )}
      <div className="card-body">{children}</div>
    </section>
  );
}

export function Field({
  label,
  hint,
  children,
  inline = true,
  disabled,
  warning,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
  inline?: boolean;
  disabled?: boolean;
  warning?: string | false | null;
}) {
  const id = useId();
  return (
    <div className={`field${inline ? " inline" : ""}${disabled ? " disabled" : ""}`} aria-describedby={hint ? id : undefined}>
      <div className="field-text">
        <span className="field-label">{label}</span>
        {hint && (
          <span className="hint" id={id}>
            {hint}
          </span>
        )}
        {warning && (
          <span className="warning-text">
            <Icon name="alert" size={13} /> {warning}
          </span>
        )}
      </div>
      <div className="field-control">{children}</div>
    </div>
  );
}

export function ToggleField({
  label,
  hint,
  checked,
  onChange,
  disabled,
  warning,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  warning?: string | false | null;
}) {
  return (
    <Field label={label} hint={hint} disabled={disabled} warning={warning}>
      <Toggle checked={checked} onChange={onChange} label={label} disabled={disabled} />
    </Field>
  );
}

export function ColorInput({ value, onChange, label }: { value: string; onChange: (v: string) => void; label: string }) {
  return (
    <label className="color-input" title={label}>
      <input type="color" aria-label={label} value={value} onChange={(e) => onChange(e.target.value)} />
      <span className="swatch" style={{ background: value }} />
      <code>{value}</code>
    </label>
  );
}

export function TextInput({
  value,
  onChange,
  placeholder,
  label,
  onEnter,
  maxLength,
}: {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  label?: string;
  onEnter?: () => void;
  maxLength?: number;
}) {
  return (
    <input
      className="text-input"
      type="text"
      value={value}
      placeholder={placeholder}
      aria-label={label ?? placeholder}
      maxLength={maxLength}
      onChange={(e) => onChange(e.target.value)}
      onKeyDown={(e) => {
        if (e.key === "Enter" && onEnter) onEnter();
      }}
    />
  );
}

/** Runs `fn` after a short countdown; returns [secondsLeft, start]. */
export function useCountdown(seconds: number, fn: () => void): [number, () => void] {
  const [left, setLeft] = useState(0);
  const fnRef = useRef(fn);
  fnRef.current = fn;
  useEffect(() => {
    if (left <= 0) return;
    const id = setTimeout(() => {
      if (left === 1) fnRef.current();
      setLeft(left - 1);
    }, 1000);
    return () => clearTimeout(id);
  }, [left]);
  return [left, () => setLeft(seconds)];
}
