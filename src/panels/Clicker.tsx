// The Simple bar and the Advanced page.

import { Icon } from "../components/Icon";
import { KeyCapture } from "../components/KeyCapture";
import { Button, Card, Field, NumberInput, Segmented, Select, Slider, Toggle, ToggleField, type Choice } from "../components/ui";
import { formatNumber } from "../i18n";
import { api } from "../lib/api";
import { outputConflicts } from "../lib/keys";
import { useLocale } from "../lib/locale";
import { store, toast, updateSettings, useApp, useSettings } from "../lib/store";
import type { MouseButton, RateUnit, Settings, TimeUnit } from "../lib/types";

const UNIT_SECONDS: Record<RateUnit, number> = { s: 1, m: 60, h: 3600, d: 86400 };

/** Cycles per second, as Rust computes it (capped by the speed limit). */
export function cyclesPerSecond(s: Settings): number {
  const max = s.cadence.extendedLimit ? 1000 : 500;
  const raw = s.cadence.mode === "rate" ? s.cadence.rate / UNIT_SECONDS[s.cadence.unit] : 1000 / Math.max(1, s.cadence.intervalMs);
  return Math.min(raw, max);
}

export async function startOrStop() {
  try {
    await api.toggleRun();
  } catch (e) {
    if (String(e) === "permissions") store.set({ showPermissions: true });
    else toast({ kind: "error", text: String(e) });
  }
}

export function RunButton({ big }: { big?: boolean }) {
  const { t, lang } = useLocale();
  const run = useApp((s) => s.run);
  const settings = useSettings();
  const cps = run.elapsed > 0.3 ? run.clicks / run.elapsed : 0;
  return (
    <button
      type="button"
      className={`run-button${run.running ? " running" : ""}${big ? " big" : ""}`}
      onClick={() => void startOrStop()}
      aria-pressed={run.running}
    >
      <Icon name={run.running ? "stop" : "play"} size={big ? 20 : 18} />
      <span className="run-label">{run.running ? t("run.stop") : t("run.start")}</span>
      <span className="run-meta">
        {run.running
          ? `${formatNumber(lang, run.clicks)} · ${formatNumber(lang, cps, 1)} ${t("run.cps")}`
          : `${formatNumber(lang, cyclesPerSecond(settings), 2)} ${t("run.cps")}`}
      </span>
    </button>
  );
}

function useUnits(short = false) {
  const { t } = useLocale();
  const rateUnits: Choice<RateUnit>[] = short
    ? [
        { value: "s", label: t("unit.shortS") },
        { value: "m", label: t("unit.shortM") },
        { value: "h", label: t("unit.shortH") },
        { value: "d", label: t("unit.shortD") },
      ]
    : [
        { value: "s", label: t("unit.perSecond") },
        { value: "m", label: t("unit.perMinute") },
        { value: "h", label: t("unit.perHour") },
        { value: "d", label: t("unit.perDay") },
      ];
  const timeUnits: Choice<TimeUnit>[] = [
    { value: "s", label: t("unit.seconds") },
    { value: "m", label: t("unit.minutes") },
    { value: "h", label: t("unit.hours") },
  ];
  return { rateUnits, timeUnits };
}

function RateInputs({ compact }: { compact?: boolean }) {
  const { t } = useLocale();
  const s = useSettings();
  const { rateUnits } = useUnits(compact);
  const max = s.cadence.extendedLimit ? 1000 : 500;
  if (s.cadence.mode === "interval") {
    return (
      <div className="inline-controls">
        <NumberInput
          label={t("speed.every")}
          value={s.cadence.intervalMs}
          min={Math.ceil(1000 / max)}
          max={86_400_000}
          suffix={t("common.ms")}
          width={compact ? 104 : 120}
          onChange={(v) =>
            updateSettings((d) => {
              d.cadence.intervalMs = v;
            })
          }
        />
      </div>
    );
  }
  return (
    <div className="inline-controls">
      <NumberInput
        label={t("speed.clicks")}
        value={s.cadence.rate}
        min={0.01}
        max={max * UNIT_SECONDS[s.cadence.unit]}
        decimals={2}
        width={compact ? 80 : 96}
        onChange={(v) =>
          updateSettings((d) => {
            d.cadence.rate = v;
          })
        }
      />
      <Select
        label={t("speed.title")}
        value={s.cadence.unit}
        options={rateUnits}
        onChange={(v) =>
          updateSettings((d) => {
            d.cadence.unit = v;
          })
        }
      />
    </div>
  );
}

function ButtonChoice({ size }: { size?: "sm" }) {
  const { t } = useLocale();
  const s = useSettings();
  const buttons: Choice<MouseButton>[] = [
    { value: "left", label: t("input.left") },
    { value: "middle", label: t("input.middle") },
    { value: "right", label: t("input.right") },
  ];
  if (s.input.kind === "keyboard") {
    return (
      <KeyCapture
        single
        allowMouse={false}
        label={t("input.key")}
        placeholder={t("input.pickKey")}
        value={s.input.key}
        onChange={(v) =>
          updateSettings((d) => {
            d.input.key = v;
          })
        }
      />
    );
  }
  return (
    <Segmented
      size={size}
      label={t("input.title")}
      value={s.input.button}
      options={buttons}
      onChange={(v) =>
        updateSettings((d) => {
          d.input.button = v;
        })
      }
    />
  );
}

function HotkeyConflict() {
  const { t } = useLocale();
  const s = useSettings();
  const error = useApp((st) => st.listenerError);
  if (error) return <span className="warning-text small">{t("hotkey.unavailable", { error })}</span>;
  if (outputConflicts(s.hotkeys.hotkey, s.input)) return <span className="warning-text small">{t("hotkey.conflict")}</span>;
  return null;
}

export function SimplePanel() {
  const { t } = useLocale();
  const s = useSettings();
  return (
    <div className="simple">
      <RunButton big />
      <div className="simple-group">
        <span className="group-label">{t("speed.title")}</span>
        <RateInputs compact />
      </div>
      <div className="simple-group">
        <span className="group-label">{s.input.kind === "keyboard" ? t("input.key") : t("input.title")}</span>
        <ButtonChoice size="sm" />
      </div>
      <div className="simple-group">
        <span className="group-label">{t("hotkey.title")}</span>
        <div className="stacked-controls">
          <KeyCapture
            compact
            label={t("hotkey.main")}
            value={s.hotkeys.hotkey}
            onChange={(v) =>
              updateSettings((d) => {
                d.hotkeys.hotkey = v;
              })
            }
          />
          <Segmented
            size="sm"
            label={t("hotkey.activation")}
            value={s.hotkeys.activation}
            options={[
              { value: "toggle", label: t("hotkey.toggle") },
              { value: "hold", label: t("hotkey.hold") },
            ]}
            onChange={(v) =>
              updateSettings((d) => {
                d.hotkeys.activation = v;
              })
            }
          />
        </div>
        <HotkeyConflict />
      </div>
    </div>
  );
}

function SpeedCard() {
  const { t, lang } = useLocale();
  const s = useSettings();
  const cps = cyclesPerSecond(s);
  const equivalent =
    s.cadence.mode === "rate"
      ? `${formatNumber(lang, 1000 / cps, cps > 100 ? 2 : 1)} ${t("common.ms")}`
      : `${formatNumber(lang, cps, 2)} ${t("run.cps")}`;
  return (
    <Card
      title={t("speed.title")}
      icon="simple"
      aside={
        <Segmented
          size="sm"
          label={t("speed.title")}
          value={s.cadence.mode}
          options={[
            { value: "rate", label: t("speed.rate") },
            { value: "interval", label: t("speed.interval") },
          ]}
          onChange={(v) =>
            updateSettings((d) => {
              d.cadence.mode = v;
            })
          }
        />
      }
    >
      <Field label={s.cadence.mode === "rate" ? t("speed.clicks") : t("speed.every")} hint={t("speed.equivalent", { value: equivalent })}>
        <RateInputs />
      </Field>
      <ToggleField
        label={t("speed.extended")}
        hint={t("speed.extendedHint")}
        checked={s.cadence.extendedLimit}
        onChange={(v) =>
          updateSettings((d) => {
            d.cadence.extendedLimit = v;
          })
        }
      />
    </Card>
  );
}

function InputCard() {
  const { t } = useLocale();
  const s = useSettings();
  const wholeRun = s.timing.dutyEnabled && s.timing.dutyMode === "hold";
  return (
    <Card
      title={t("input.title")}
      icon={s.input.kind === "mouse" ? "mouse" : "keyboard"}
      aside={
        <Segmented
          size="sm"
          label={t("input.title")}
          value={s.input.kind}
          options={[
            { value: "mouse", label: t("input.mouse"), icon: "mouse" },
            { value: "keyboard", label: t("input.keyboard"), icon: "keyboard" },
          ]}
          onChange={(v) =>
            updateSettings((d) => {
              d.input.kind = v;
            })
          }
        />
      }
    >
      <Field label={s.input.kind === "mouse" ? t("input.title") : t("input.key")}>
        <ButtonChoice />
      </Field>
      {s.input.kind === "keyboard" && (
        <ToggleField
          label={t("input.uppercase")}
          checked={s.input.uppercase}
          onChange={(v) =>
            updateSettings((d) => {
              d.input.uppercase = v;
            })
          }
        />
      )}
      <ToggleField
        label={t("input.doubleClick")}
        disabled={wholeRun}
        checked={s.timing.doubleClick}
        onChange={(v) =>
          updateSettings((d) => {
            d.timing.doubleClick = v;
          })
        }
      />
    </Card>
  );
}

function HotkeyCard() {
  const { t } = useLocale();
  const s = useSettings();
  const h = s.hotkeys;
  return (
    <Card title={t("hotkey.title")} icon="keyboard">
      <Field label={t("hotkey.main")}>
        <KeyCapture
          label={t("hotkey.main")}
          value={h.hotkey}
          onChange={(v) =>
            updateSettings((d) => {
              d.hotkeys.hotkey = v;
            })
          }
        />
      </Field>
      <HotkeyConflict />
      <Field label={t("hotkey.activation")}>
        <Segmented
          size="sm"
          label={t("hotkey.activation")}
          value={h.activation}
          options={[
            { value: "toggle", label: t("hotkey.toggle") },
            { value: "hold", label: t("hotkey.hold") },
          ]}
          onChange={(v) =>
            updateSettings((d) => {
              d.hotkeys.activation = v;
            })
          }
        />
      </Field>
      <Field label={t("hotkey.master")} hint={t("hotkey.masterHint")}>
        <div className="inline-controls">
          <KeyCapture
            compact
            label={t("hotkey.master")}
            placeholder={t("common.none")}
            value={h.master}
            onChange={(v) =>
              updateSettings((d) => {
                d.hotkeys.master = v;
              })
            }
          />
          {h.master && (
            <Segmented
              size="sm"
              label={t("hotkey.masterMode")}
              value={h.masterMode}
              options={[
                { value: "toggle", label: t("hotkey.toggle") },
                { value: "hold", label: t("hotkey.hold") },
              ]}
              onChange={(v) =>
                updateSettings((d) => {
                  d.hotkeys.masterMode = v;
                })
              }
            />
          )}
        </div>
      </Field>
      <ToggleField
        label={t("hotkey.strict")}
        hint={t("hotkey.strictHint")}
        checked={h.strictModifiers}
        onChange={(v) =>
          updateSettings((d) => {
            d.hotkeys.strictModifiers = v;
          })
        }
      />
      <ToggleField
        label={t("hotkey.ignoreSynthetic")}
        checked={h.ignoreSynthetic}
        onChange={(v) =>
          updateSettings((d) => {
            d.hotkeys.ignoreSynthetic = v;
          })
        }
      />
    </Card>
  );
}

function TimingCard() {
  const { t } = useLocale();
  const s = useSettings();
  const tm = s.timing;
  const wholeRun = tm.dutyEnabled && tm.dutyMode === "hold";
  return (
    <Card title={t("timing.title")} icon="clock">
      <Field label={t("timing.duty")} hint={wholeRun ? t("timing.dutyHoldHint") : t("timing.dutyHint")}>
        <Toggle
          label={t("timing.duty")}
          checked={tm.dutyEnabled}
          onChange={(v) =>
            updateSettings((d) => {
              d.timing.dutyEnabled = v;
            })
          }
        />
      </Field>
      {tm.dutyEnabled && (
        <div className="sub-fields">
          <Segmented
            size="sm"
            label={t("timing.duty")}
            value={tm.dutyMode}
            options={[
              { value: "click", label: t("timing.dutyClick") },
              { value: "hold", label: t("timing.dutyHold") },
            ]}
            onChange={(v) =>
              updateSettings((d) => {
                d.timing.dutyMode = v;
              })
            }
          />
          {!wholeRun && (
            <Slider
              label={t("timing.duty")}
              value={tm.dutyPercent}
              min={1}
              max={100}
              format={(v) => `${v} %`}
              onChange={(v) =>
                updateSettings((d) => {
                  d.timing.dutyPercent = v;
                })
              }
            />
          )}
        </div>
      )}
      <Field label={t("timing.randomize")} hint={t("timing.randomizeHint")} disabled={wholeRun}>
        <Toggle
          label={t("timing.randomize")}
          disabled={wholeRun}
          checked={tm.randomizeEnabled}
          onChange={(v) =>
            updateSettings((d) => {
              d.timing.randomizeEnabled = v;
            })
          }
        />
      </Field>
      {tm.randomizeEnabled && !wholeRun && (
        <div className="sub-fields">
          <Slider
            label={t("timing.randomize")}
            value={tm.randomizePercent}
            min={1}
            max={200}
            format={(v) => `± ${v} %`}
            onChange={(v) =>
              updateSettings((d) => {
                d.timing.randomizePercent = v;
              })
            }
          />
        </div>
      )}
    </Card>
  );
}

function LimitsCard() {
  const { t } = useLocale();
  const s = useSettings();
  const l = s.limits;
  const { timeUnits } = useUnits();
  return (
    <Card title={t("limits.title")} icon="stop">
      <Field label={t("limits.clicks")}>
        <div className="inline-controls">
          <NumberInput
            label={t("limits.clicks")}
            value={l.clicks}
            min={1}
            max={100_000_000}
            width={110}
            disabled={!l.clicksEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.limits.clicks = v;
              })
            }
          />
          <Toggle
            label={t("limits.clicks")}
            checked={l.clicksEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.limits.clicksEnabled = v;
              })
            }
          />
        </div>
      </Field>
      <Field label={t("limits.time")}>
        <div className="inline-controls">
          <NumberInput
            label={t("limits.time")}
            value={l.time}
            min={1}
            max={1_000_000}
            decimals={1}
            width={80}
            disabled={!l.timeEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.limits.time = v;
              })
            }
          />
          <Select
            label={t("limits.time")}
            value={l.timeUnit}
            options={timeUnits}
            disabled={!l.timeEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.limits.timeUnit = v;
              })
            }
          />
          <Toggle
            label={t("limits.time")}
            checked={l.timeEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.limits.timeEnabled = v;
              })
            }
          />
        </div>
      </Field>
    </Card>
  );
}

function SidesEditor<K extends string>({
  keys,
  values,
  onChange,
  labels,
}: {
  keys: K[];
  values: Record<K, number>;
  onChange: (key: K, v: number) => void;
  labels: Record<K, string>;
}) {
  const { t } = useLocale();
  return (
    <div className="sides">
      {keys.map((k) => (
        <label key={k} className="side">
          <span>{labels[k]}</span>
          <NumberInput label={labels[k]} value={values[k]} min={0} max={10000} suffix={t("common.px")} width={84} onChange={(v) => onChange(k, v)} />
        </label>
      ))}
    </div>
  );
}

function SafetyCard() {
  const { t, os } = useLocale();
  const s = useSettings();
  const caps = useApp((st) => st.capabilities);
  const f = s.failsafe;
  const noCursor = caps ? !caps.cursorPosition : false;
  const switcherKeys = os === "macos" ? "⌘ Tab" : "Alt + Tab";
  return (
    <Card
      title={t("safety.title")}
      icon="shield"
      className="span-2"
      aside={
        <Button size="sm" icon="eye" kind="ghost" onClick={() => void api.overlayOpen("preview")}>
          {t("safety.preview")}
        </Button>
      }
    >
      {noCursor && <p className="notice warning">{t("safety.noCursor")}</p>}
      <div className="two-col">
        <div>
          <ToggleField
            label={t("safety.corners")}
            checked={f.cornersEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.failsafe.cornersEnabled = v;
              })
            }
          />
          {f.cornersEnabled && (
            <SidesEditor
              keys={["topLeft", "topRight", "bottomLeft", "bottomRight"]}
              values={f.corners}
              labels={{
                topLeft: t("safety.topLeft"),
                topRight: t("safety.topRight"),
                bottomLeft: t("safety.bottomLeft"),
                bottomRight: t("safety.bottomRight"),
              }}
              onChange={(k, v) =>
                updateSettings((d) => {
                  d.failsafe.corners[k] = v;
                })
              }
            />
          )}
        </div>
        <div>
          <ToggleField
            label={t("safety.edges")}
            checked={f.edgesEnabled}
            onChange={(v) =>
              updateSettings((d) => {
                d.failsafe.edgesEnabled = v;
              })
            }
          />
          {f.edgesEnabled && (
            <SidesEditor
              keys={["top", "right", "bottom", "left"]}
              values={f.edges}
              labels={{ top: t("safety.top"), right: t("safety.right"), bottom: t("safety.bottom"), left: t("safety.left") }}
              onChange={(k, v) =>
                updateSettings((d) => {
                  d.failsafe.edges[k] = v;
                })
              }
            />
          )}
        </div>
      </div>
      <ToggleField
        label={t("safety.taskSwitcher")}
        hint={t("safety.taskSwitcherHint", { keys: switcherKeys })}
        checked={f.taskSwitcher}
        onChange={(v) =>
          updateSettings((d) => {
            d.failsafe.taskSwitcher = v;
          })
        }
      />
      <ToggleField
        label={t("safety.apps")}
        hint={t("safety.appsHint", { count: f.processes.filter((p) => p.enabled).length })}
        checked={f.processFilterEnabled}
        onChange={(v) =>
          updateSettings((d) => {
            d.failsafe.processFilterEnabled = v;
          })
        }
      />
    </Card>
  );
}

export function AdvancedPanel() {
  return (
    <div className="page-scroll">
      <div className="toolbar">
        <RunButton />
      </div>
      <div className="grid">
        <SpeedCard />
        <InputCard />
        <TimingCard />
        <HotkeyCard />
        <LimitsCard />
        <SafetyCard />
      </div>
    </div>
  );
}
