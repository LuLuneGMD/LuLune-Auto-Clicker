// Settings: a searchable list of sections.

import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Icon } from "../components/Icon";
import { KeyCapture } from "../components/KeyCapture";
import {
  Button,
  Card,
  ColorInput,
  Field,
  IconButton,
  NumberInput,
  Segmented,
  Select,
  Slider,
  TextInput,
  Toggle,
  ToggleField,
  useCountdown,
  type Choice,
} from "../components/ui";
import { formatDuration, formatNumber, type TKey } from "../i18n";
import { api } from "../lib/api";
import { useLocale } from "../lib/locale";
import { BUILTIN, playSlot } from "../lib/sound";
import { adoptSettings, refreshStats, store, toast, updateSettings, useApp, useSettings } from "../lib/store";
import { ACCENTS, resolvePalette, TOKENS } from "../lib/theme";
import type { BenchResult, Keybinds, Page, PageLook, Settings, SoundSlot } from "../lib/types";
import { cyclesPerSecond } from "./Clicker";

type SectionId =
  | "general"
  | "behavior"
  | "appearance"
  | "indicator"
  | "sounds"
  | "keybinds"
  | "apps"
  | "presets"
  | "maintenance"
  | "developer";

interface Item {
  /** Labels the search looks at. */
  words: TKey[];
  /** Column on long pages; full width without one. */
  column?: 1 | 2;
  render: () => ReactNode;
}

interface Section {
  id: SectionId;
  intro?: TKey;
  items: Item[];
}

const set = updateSettings;

// -- General ----------------------------------------------------------------

function StatsCard() {
  const { t, lang } = useLocale();
  const view = useApp((s) => s.stats);
  useEffect(() => {
    void refreshStats();
  }, []);
  if (!view) return null;
  const st = view.stats;
  const max = Math.max(1, ...view.series.map(([, d]) => d.clicks));
  return (
    <Card title={t("general.stats")} aside={<Button size="sm" kind="ghost" onClick={async () => {
      if (await ask(t("common.confirm"), { kind: "warning" })) {
        await api.resetStats();
        await refreshStats();
      }
    }}>{t("general.resetStats")}</Button>}>
      <div className="stat-tiles">
        <div className="tile">
          <span className="tile-value">{formatNumber(lang, st.totalClicks)}</span>
          <span className="tile-label">{t("general.totalClicks")}</span>
        </div>
        <div className="tile">
          <span className="tile-value">{formatDuration(lang, st.totalSeconds)}</span>
          <span className="tile-label">{t("general.totalTime")}</span>
        </div>
        <div className="tile">
          <span className="tile-value">{formatNumber(lang, st.totalSessions)}</span>
          <span className="tile-label">{t("general.sessions")}</span>
        </div>
        <div className="tile">
          <span className="tile-value">{st.fastestCps > 0 ? `${formatNumber(lang, st.fastestCps, 1)} ${t("run.cps")}` : "—"}</span>
          <span className="tile-label">{t("general.fastest")}</span>
        </div>
        <div className="tile">
          <span className="tile-value">{view.streak}</span>
          <span className="tile-label">{t("general.streak")}</span>
        </div>
      </div>
      <div className="chart" role="img" aria-label={t("general.last30")}>
        {view.series.map(([date, day]) => (
          <span key={date} className="bar" style={{ height: `${Math.max(2, (day.clicks / max) * 100)}%` }} title={`${date}: ${formatNumber(lang, day.clicks)} ${t("run.clicks")}`} />
        ))}
      </div>
      <span className="chart-caption">{t("general.last30")}</span>
    </Card>
  );
}

function AboutCard() {
  const { t } = useLocale();
  const brand = useApp((s) => s.boot?.brand);
  const portable = useApp((s) => s.boot?.paths.portable);
  if (!brand) return null;
  return (
    <Card title={t("general.about")}>
      <div className="about">
        <img src="/logo.svg" alt="" width={44} height={44} />
        <div>
          <strong>
            {brand.name} {brand.version}
          </strong>
          <p className="muted small">{t("general.aboutText")}</p>
          {portable && <p className="muted small">{t("general.portable")}</p>}
        </div>
        <span className="grow" />
        {brand.website && (
          <Button size="sm" kind="ghost" onClick={() => void openUrl(brand.website)}>
            {t("general.website")}
          </Button>
        )}
        {brand.repository && (
          <Button size="sm" kind="ghost" onClick={() => void openUrl(brand.repository)}>
            {t("general.source")}
          </Button>
        )}
      </div>
    </Card>
  );
}

// -- Appearance -------------------------------------------------------------

function AccentPicker() {
  const { t } = useLocale();
  const s = useSettings();
  return (
    <div className="accents">
      {ACCENTS.map((c) => (
        <button
          key={c}
          type="button"
          className={`accent-swatch${s.appearance.accent.toLowerCase() === c ? " active" : ""}`}
          style={{ background: c }}
          title={c}
          aria-label={c}
          onClick={() => set((d) => void (d.appearance.accent = c))}
        />
      ))}
      <ColorInput label={t("appearance.custom")} value={s.appearance.accent} onChange={(v) => set((d) => void (d.appearance.accent = v))} />
    </div>
  );
}

const PAGES: Page[] = ["simple", "advanced", "zones", "points", "settings"];

function LookEditor() {
  const { t } = useLocale();
  const s = useSettings();
  const a = s.appearance;
  const [page, setPage] = useState<Page>("simple");
  const look: PageLook = a.perPageLook ? a.pageLooks[page] ?? a.look : a.look;
  const edit = (fn: (l: PageLook) => void) =>
    set((d) => {
      if (d.appearance.perPageLook) {
        const current = structuredClone(d.appearance.pageLooks[page] ?? d.appearance.look);
        fn(current);
        d.appearance.pageLooks[page] = current;
      } else fn(d.appearance.look);
    });
  const pageNames: Record<Page, string> = {
    simple: t("nav.simple"),
    advanced: t("nav.advanced"),
    zones: t("nav.zones"),
    points: t("nav.points"),
    settings: t("nav.settings"),
  };
  return (
    <Card title={t("appearance.look")}>
      <ToggleField label={t("appearance.perPage")} checked={a.perPageLook} onChange={(v) => set((d) => void (d.appearance.perPageLook = v))} />
      {a.perPageLook && (
        <Field label={t("appearance.page")}>
          <Select label={t("appearance.page")} value={page} options={PAGES.map((p) => ({ value: p, label: pageNames[p] }))} onChange={setPage} />
        </Field>
      )}
      <Field label={t("appearance.windowOpacity")}>
        <Slider label={t("appearance.windowOpacity")} value={look.windowOpacity} min={30} max={100} format={(v) => `${v} %`} onChange={(v) => edit((l) => (l.windowOpacity = v))} />
      </Field>
      <Field label={t("appearance.image")}>
        <div className="inline-controls">
          {look.image && <span className="file-name" title={look.image}>{look.image.split(/[\\/]/).pop()}</span>}
          <Button
            size="sm"
            onClick={async () => {
              const path = await open({ multiple: false, filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }] });
              if (typeof path === "string") edit((l) => (l.image = path));
            }}
          >
            {t("common.choose")}
          </Button>
          {look.image && <IconButton icon="close" title={t("common.remove")} onClick={() => edit((l) => (l.image = ""))} />}
        </div>
      </Field>
      {look.image && (
        <>
          <Field label={t("appearance.imageOpacity")}>
            <Slider label={t("appearance.imageOpacity")} value={look.imageOpacity} min={0} max={100} format={(v) => `${v} %`} onChange={(v) => edit((l) => (l.imageOpacity = v))} />
          </Field>
          <Field label={t("appearance.imageBlur")}>
            <Slider label={t("appearance.imageBlur")} value={look.imageBlur} min={0} max={24} format={(v) => `${v} px`} onChange={(v) => edit((l) => (l.imageBlur = v))} />
          </Field>
        </>
      )}
      <Field label={t("appearance.panelOpacity")}>
        <Slider label={t("appearance.panelOpacity")} value={look.panelOpacity} min={0} max={100} format={(v) => `${v} %`} onChange={(v) => edit((l) => (l.panelOpacity = v))} />
      </Field>
      <Field label={t("appearance.panelBlur")}>
        <Slider label={t("appearance.panelBlur")} value={look.panelBlur} min={0} max={24} format={(v) => `${v} px`} onChange={(v) => edit((l) => (l.panelBlur = v))} />
      </Field>
    </Card>
  );
}

function ProfilesCard() {
  const { t } = useLocale();
  const s = useSettings();
  const a = s.appearance;
  const tokenLabel = (k: (typeof TOKENS)[number]) => t(`token.${k}`);
  return (
    <Card
      title={t("appearance.profiles")}
      aside={
        <Button
          size="sm"
          disabled={a.profiles.length >= 20}
          onClick={() =>
            set((d) => {
              const palette = resolvePalette(d.appearance);
              const id = "";
              d.appearance.profiles.push({
                id,
                name: t("appearance.profileName", { n: d.appearance.profiles.length + 1 }),
                base: palette.base,
                accent: palette.accent,
                tokens: { ...palette.tokens },
              });
            })
          }
        >
          {t("appearance.saveProfile")}
        </Button>
      }
    >
      {a.profiles.length > 0 && (
        <ul className="profile-list">
          {a.profiles.map((p, i) => {
            const edit = (fn: (x: typeof p) => void) => set((d) => {
              const x = d.appearance.profiles[i];
              if (x) fn(x);
            });
            const active = a.theme === "profile" && a.activeProfile === p.id;
            return (
              <li key={p.id || i} className={active ? "active" : ""}>
                <div className="row-head">
                  <TextInput label={t("common.name")} value={p.name} maxLength={40} onChange={(v) => edit((x) => (x.name = v))} />
                  <Segmented
                    size="sm"
                    label={t("appearance.theme")}
                    value={p.base === "light" ? "light" : "dark"}
                    options={[
                      { value: "dark", label: t("appearance.dark") },
                      { value: "light", label: t("appearance.light") },
                    ]}
                    onChange={(v) => edit((x) => (x.base = v))}
                  />
                  <ColorInput label={t("appearance.accent")} value={p.accent} onChange={(v) => edit((x) => (x.accent = v))} />
                  <Button
                    size="sm"
                    kind={active ? "primary" : "secondary"}
                    onClick={() =>
                      set((d) => {
                        d.appearance.theme = "profile";
                        d.appearance.activeProfile = p.id;
                      })
                    }
                  >
                    {t("appearance.useProfile")}
                  </Button>
                  <IconButton
                    icon="trash"
                    className="danger"
                    title={t("common.delete")}
                    onClick={() => set((d) => void d.appearance.profiles.splice(i, 1))}
                  />
                </div>
                <div className="token-grid">
                  {TOKENS.map((k) => (
                    <label key={k} className="token">
                      <span>{tokenLabel(k)}</span>
                      <ColorInput label={tokenLabel(k)} value={p.tokens[k] ?? "#000000"} onChange={(v) => edit((x) => (x.tokens[k] = v))} />
                    </label>
                  ))}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}

// -- Indicator ---------------------------------------------------------------

function IndicatorPreview() {
  const s = useSettings();
  const i = s.indicator;
  const color = i.color === "custom" ? i.customColor : i.color === "black" ? "#000000" : i.color === "white" ? "#ffffff" : s.appearance.accent;
  return (
    <div className="indicator-stage">
      <div className={`indicator-chip bg-${i.background}${i.flash ? " flash" : ""}`} style={{ "--ind-color": color, "--ind-size": `${Math.min(i.size, 64)}px`, "--ind-dim": i.flashDim / 100, "--ind-bg": i.backgroundStrength / 100 } as React.CSSProperties}>
        <span className="ind-dot" />
        {i.countdown && <span className="ind-text">1:05</span>}
      </div>
    </div>
  );
}

// -- Sounds ------------------------------------------------------------------

function SoundRow({ slot: name, label }: { slot: "start" | "stop" | "click"; label: string }) {
  const { t } = useLocale();
  const s = useSettings();
  const slot: SoundSlot = s.sounds[name];
  const edit = (fn: (x: SoundSlot) => void) => set((d) => fn(d.sounds[name]));
  const custom = !slot.source.startsWith("builtin:");
  const options: Choice<string>[] = [
    ...BUILTIN.map((b) => ({ value: `builtin:${b}`, label: t(`sounds.builtin.${b}` as TKey) })),
    ...s.sounds.recent.map((r) => ({ value: r, label: r.split(/[\\/]/).pop() ?? r })),
  ];
  if (custom && slot.source && !options.some((o) => o.value === slot.source)) {
    options.push({ value: slot.source, label: slot.source.split(/[\\/]/).pop() ?? slot.source });
  }
  return (
    <div className={`sound-row${slot.enabled ? "" : " off"}`}>
      <Toggle label={label} checked={slot.enabled} onChange={(v) => edit((x) => (x.enabled = v))} />
      <span className="sound-name">{label}</span>
      <Select label={t("sounds.source")} value={slot.source} options={options} onChange={(v) => edit((x) => (x.source = v))} />
      <IconButton
        icon="folder"
        title={t("sounds.custom")}
        onClick={async () => {
          const path = await open({ multiple: false, filters: [{ name: "Audio", extensions: ["wav", "mp3", "ogg", "flac", "m4a"] }] });
          if (typeof path !== "string") return;
          set((d) => {
            d.sounds[name].source = path;
            d.sounds.recent = [path, ...d.sounds.recent.filter((r) => r !== path)].slice(0, 6);
          });
        }}
      />
      <Slider label={t("sounds.volume")} value={slot.volume} min={0} max={100} format={(v) => `${v}`} onChange={(v) => edit((x) => (x.volume = v))} />
      <IconButton icon="play" title={t("common.test")} onClick={() => void playSlot(slot, { muted: false, volume: s.sounds.volume }, 0, true)} />
      {custom && (
        <div className="trim">
          <label>
            <span>{t("sounds.trimStart")}</span>
            <NumberInput label={t("sounds.trimStart")} value={slot.trimStartMs} min={0} max={10000} suffix={t("common.ms")} width={92} onChange={(v) => edit((x) => (x.trimStartMs = v))} />
          </label>
          <label>
            <span>{t("sounds.trimEnd")}</span>
            <NumberInput label={t("sounds.trimEnd")} value={slot.trimEndMs} min={0} max={10000} suffix={t("common.ms")} width={92} onChange={(v) => edit((x) => (x.trimEndMs = v))} />
          </label>
        </div>
      )}
    </div>
  );
}

// -- Keybinds ----------------------------------------------------------------

const KEYBIND_KEYS: (keyof Keybinds)[] = [
  "showSimple",
  "showAdvanced",
  "showZones",
  "showPoints",
  "showSettings",
  "toggleActivation",
  "toggleInputKind",
  "toggleDoubleClick",
  "toggleDutyMode",
  "toggleRandomize",
  "toggleLimits",
  "toggleCorners",
  "toggleEdges",
  "toggleZones",
  "togglePoints",
  "toggleStopWhenComplete",
];

// -- App filter --------------------------------------------------------------

function AppsCard() {
  const { t } = useLocale();
  const s = useSettings();
  const caps = useApp((st) => st.capabilities);
  const f = s.failsafe;
  const [name, setName] = useState("");
  const [running, setRunning] = useState<string[]>([]);
  useEffect(() => {
    void api.runningApps().then(setRunning);
  }, []);
  const add = (n: string) => {
    const clean = n.trim();
    if (!clean) return;
    set((d) => {
      if (!d.failsafe.processes.some((p) => p.name.toLowerCase() === clean.toLowerCase())) d.failsafe.processes.push({ name: clean, enabled: true });
      d.failsafe.processFilterEnabled = true;
    });
    setName("");
  };
  const [left, pick] = useCountdown(3, async () => {
    const app = await api.foregroundApp();
    if (app) add(app);
  });
  return (
    <Card title={t("settings.apps")} aside={<Toggle label={t("apps.enabled")} checked={f.processFilterEnabled} onChange={(v) => set((d) => void (d.failsafe.processFilterEnabled = v))} />} muted={!f.processFilterEnabled}>
      <p className="muted small">{t("apps.intro")}</p>
      {caps && !caps.foregroundApp && <p className="notice warning">{t("apps.unavailable")}</p>}
      <Segmented
        label={t("settings.apps")}
        value={f.processMode}
        options={[
          { value: "whitelist", label: t("apps.whitelist") },
          { value: "blacklist", label: t("apps.blacklist") },
        ]}
        onChange={(v) => set((d) => void (d.failsafe.processMode = v))}
      />
      <div className="inline-controls wrap">
        <TextInput value={name} onChange={setName} placeholder={t("apps.placeholder")} onEnter={() => add(name)} maxLength={120} />
        <Button onClick={() => add(name)}>
          {t("common.add")}
        </Button>
        <Select
          label={t("apps.running")}
          value=""
          options={[{ value: "", label: t("apps.running") }, ...running.map((r) => ({ value: r, label: r }))]}
          onChange={(v) => v && add(v)}
        />
        <Button kind="ghost" disabled={left > 0} onClick={pick}>
          {left > 0 ? t("apps.picking", { n: left }) : t("apps.pick")}
        </Button>
      </div>
      {f.processes.length === 0 ? (
        <p className="empty">{t("apps.empty")}</p>
      ) : (
        <ul className="chip-list">
          {f.processes.map((p, i) => (
            <li key={p.name} className={p.enabled ? "" : "off"}>
              <Toggle label={p.name} checked={p.enabled} onChange={(v) => set((d) => {
                const x = d.failsafe.processes[i];
                if (x) x.enabled = v;
              })} />
              <span>{p.name}</span>
              <IconButton icon="close" title={t("common.remove")} onClick={() => set((d) => void d.failsafe.processes.splice(i, 1))} />
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

// -- Presets -----------------------------------------------------------------

function PresetsCard() {
  const { t } = useLocale();
  const s = useSettings();
  const [name, setName] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const run = async (action: Parameters<typeof api.preset>[0]) => {
    try {
      adoptSettings(await api.preset(action));
    } catch (e) {
      toast({ kind: "error", text: String(e) });
    }
  };
  const ids = s.presets.map((p) => p.id);
  return (
    <Card>
      <p className="muted small">{t("presets.intro")}</p>
      <div className="inline-controls wrap">
        <TextInput value={name} onChange={setName} placeholder={t("presets.placeholder")} maxLength={40} onEnter={() => name.trim() && void run({ kind: "create", name }).then(() => setName(""))} />
        <Button disabled={!name.trim()} onClick={() => void run({ kind: "create", name }).then(() => setName(""))}>
          {t("presets.create")}
        </Button>
        <span className="grow" />
        <Button
          size="sm"
          kind="ghost"
          disabled={s.presets.length === 0}
          onClick={async () => {
            const path = await save({ defaultPath: "presets.json", filters: [{ name: "JSON", extensions: ["json"] }] });
            if (path) await api.presetExport(ids, path);
          }}
        >
          {t("presets.export")}
        </Button>
        <Button
          size="sm"
          kind="ghost"
          onClick={async () => {
            const path = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
            if (typeof path !== "string") return;
            try {
              const result = await api.presetImport(path);
              adoptSettings(result.settings);
              toast({ kind: "info", text: t("presets.imported", { n: result.count }) });
            } catch (e) {
              toast({ kind: "error", text: String(e) });
            }
          }}
        >
          {t("presets.import")}
        </Button>
      </div>
      {s.presets.length === 0 ? (
        <p className="empty">{t("presets.empty")}</p>
      ) : (
        <ul className="preset-list">
          {s.presets.map((p, i) => (
            <li key={p.id} className={s.activePreset === p.id ? "active" : ""}>
              {renaming === p.id ? (
                <TextInput
                  value={draft}
                  onChange={setDraft}
                  maxLength={40}
                  onEnter={() => void run({ kind: "rename", id: p.id, name: draft }).then(() => setRenaming(null))}
                />
              ) : (
                <button type="button" className="preset-name" onClick={() => void run({ kind: "apply", id: p.id })} title={t("common.apply")}>
                  {p.name}
                </button>
              )}
              {s.activePreset === p.id && <span className="badge ok">{t("presets.active")}</span>}
              <span className="grow" />
              <IconButton icon="pencil" title={t("common.rename")} onClick={() => (renaming === p.id ? void run({ kind: "rename", id: p.id, name: draft }).then(() => setRenaming(null)) : (setRenaming(p.id), setDraft(p.name)))} />
              <IconButton icon="refresh" title={t("presets.overwrite")} onClick={() => void run({ kind: "overwrite", id: p.id })} />
              <IconButton icon="copy" title={t("common.duplicate")} onClick={() => void run({ kind: "duplicate", id: p.id })} />
              <IconButton icon="up" title={t("common.moveUp")} disabled={i === 0} onClick={() => void run({ kind: "reorder", ids: swap(ids, i, i - 1) })} />
              <IconButton icon="down" title={t("common.moveDown")} disabled={i === ids.length - 1} onClick={() => void run({ kind: "reorder", ids: swap(ids, i, i + 1) })} />
              <IconButton icon="trash" className="danger" title={t("common.delete")} onClick={() => void run({ kind: "delete", id: p.id })} />
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

function swap(ids: string[], a: number, b: number): string[] {
  const next = ids.slice();
  const x = next[a];
  const y = next[b];
  if (x === undefined || y === undefined) return next;
  next[a] = y;
  next[b] = x;
  return next;
}

// -- Maintenance -------------------------------------------------------------

function PermissionsCard() {
  const { t } = useLocale();
  const caps = useApp((s) => s.capabilities);
  if (!caps || (caps.os !== "macos" && caps.backend !== "wayland")) return null;
  const missing = caps.missingPermissions;
  return (
    <Card title={t("maintenance.permissions")}>
      {missing.length === 0 ? <p className="muted small">{t("maintenance.allGranted")}</p> : null}
      <div className="inline-controls wrap">
        {missing.length > 0 && (
          <Button kind="primary" onClick={() => store.set({ showPermissions: true })}>
            {t("perm.open")}
          </Button>
        )}
        {caps.backend === "wayland" && (
          <Button
            onClick={async () => {
              try {
                await api.installInputRule();
                toast({ kind: "info", text: t("maintenance.ruleInstalled") });
                store.set({ capabilities: await api.refreshCapabilities() });
              } catch (e) {
                toast({ kind: "error", text: String(e) });
              }
            }}
          >
            {t("maintenance.installRule")}
          </Button>
        )}
        <Button kind="ghost" onClick={async () => store.set({ capabilities: await api.refreshCapabilities(), listenerError: await api.retryListener() })}>
          {t("perm.check")}
        </Button>
      </div>
    </Card>
  );
}

// -- Developer ---------------------------------------------------------------

function LiveMeter() {
  const { t, lang } = useLocale();
  const s = useSettings();
  const run = useApp((st) => st.run);
  const last = useApp((st) => st.lastStop);
  const requested = cyclesPerSecond(s) * (s.timing.doubleClick ? 2 : 1);
  const measured = run.running ? (run.elapsed > 0.3 ? run.clicks / run.elapsed : 0) : (last?.cps ?? 0);
  const error = requested > 0 && measured > 0 ? ((measured - requested) / requested) * 100 : null;
  return (
    <Card title={t("dev.live")}>
      <div className="stat-tiles">
        <div className="tile">
          <span className="tile-value">{formatNumber(lang, requested, 2)}</span>
          <span className="tile-label">{t("dev.requested")}</span>
        </div>
        <div className="tile">
          <span className="tile-value">{measured ? formatNumber(lang, measured, 2) : "—"}</span>
          <span className="tile-label">{t("dev.measured")}</span>
        </div>
        <div className="tile">
          <span className="tile-value">{error === null ? "—" : `${error >= 0 ? "+" : ""}${formatNumber(lang, error, 2)} %`}</span>
          <span className="tile-label">{t("dev.error")}</span>
        </div>
      </div>
    </Card>
  );
}

function BenchmarkCard() {
  const { t, lang } = useLocale();
  const [rate, setRate] = useState(100);
  const [seconds, setSeconds] = useState(5);
  const [random, setRandom] = useState(false);
  const [busy, setBusy] = useState(false);
  const [results, setResults] = useState<BenchResult[]>([]);
  const us = (v: number | null) => (v === null ? "—" : `${formatNumber(lang, v)} µs`);
  return (
    <Card title={t("dev.benchmark")}>
      <p className="muted small">{t("dev.benchmarkHint")}</p>
      <div className="inline-controls wrap">
        <Select
          label={t("dev.rate")}
          value={String(rate)}
          options={[10, 50, 100, 250, 500, 1000].map((r) => ({ value: String(r), label: `${r} ${t("run.cps")}` }))}
          onChange={(v) => setRate(Number(v))}
        />
        <Select
          label={t("dev.duration")}
          value={String(seconds)}
          options={[3, 5, 10].map((r) => ({ value: String(r), label: `${r} ${t("unit.s")}` }))}
          onChange={(v) => setSeconds(Number(v))}
        />
        <label className="inline-check">
          <Toggle label={t("dev.randomized")} checked={random} onChange={setRandom} />
          <span>{t("dev.randomized")}</span>
        </label>
        <Button
          disabled={busy}
          onClick={async () => {
            setBusy(true);
            try {
              const r = await api.benchmark(rate, random ? 35 : null, seconds);
              setResults((list) => [r, ...list].slice(0, 8));
            } catch (e) {
              toast({ kind: "error", text: String(e) });
            } finally {
              setBusy(false);
            }
          }}
        >
          {busy ? t("dev.running") : t("dev.run")}
        </Button>
      </div>
      {results.length > 0 && (
        <table className="bench">
          <thead>
            <tr>
              <th>{t("dev.requested")}</th>
              <th>{t("dev.measured")}</th>
              <th>{t("dev.error")}</th>
              <th>{t("dev.lateness")}</th>
              <th>{t("dev.cpu")}</th>
            </tr>
          </thead>
          <tbody>
            {results.map((r, i) => (
              <tr key={i}>
                <td>
                  {r.requested}
                  {r.randomized ? " ±35 %" : ""}
                </td>
                <td>{formatNumber(lang, r.measured, 3)}</td>
                <td className={Math.abs(r.errorPercent) < 1 ? "ok" : "bad"}>{formatNumber(lang, r.errorPercent, 3)} %</td>
                <td>
                  {us(r.lateP50Us)} / {us(r.lateP99Us)}
                </td>
                <td>{formatNumber(lang, r.cpuPercent, 1)} %</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Card>
  );
}

function SystemCard() {
  const { t } = useLocale();
  const caps = useApp((s) => s.capabilities);
  const boot = useApp((s) => s.boot);
  if (!caps || !boot) return null;
  return (
    <Card title={t("dev.system")}>
      <dl className="facts">
        <dt>{t("dev.backend")}</dt>
        <dd>
          {caps.os} · {caps.backend}
        </dd>
        <dt>{t("dev.logFile")}</dt>
        <dd>
          <code>{boot.paths.logFile}</code>
        </dd>
        <dt>{t("dev.limitations")}</dt>
        <dd>
          {caps.limitations.length === 0 ? (
            "—"
          ) : (
            <ul>
              {caps.limitations.map((l) => (
                <li key={l}>{t(`limit.${l}` as TKey)}</li>
              ))}
            </ul>
          )}
        </dd>
      </dl>
    </Card>
  );
}

// -- sections ----------------------------------------------------------------

const renderItem = (item: Item, i: number) => (
  <div key={i} className="settings-item">
    {item.render()}
  </div>
);

/** Full-width items, then the two columns, then what follows them. */
function Arranged({ items }: { items: Item[] }) {
  const first = items.findIndex((item) => item.column);
  if (first < 0) return <>{items.map(renderItem)}</>;
  return (
    <>
      {items.slice(0, first).map(renderItem)}
      <div className="paired">
        {[1, 2].map((n) => (
          <div key={n}>{items.filter((item) => item.column === n).map(renderItem)}</div>
        ))}
      </div>
      {items.slice(first).filter((item) => !item.column).map(renderItem)}
    </>
  );
}

function useSections(): Section[] {
  const { t } = useLocale();
  const s = useSettings();
  const caps = useApp((st) => st.capabilities);
  const updater = useApp((st) => st.boot?.brand.updater);
  const a = s.appearance;
  const b = s.behavior;
  const i = s.indicator;
  const isWindows = caps?.os === "windows";

  const toggle = (key: TKey, get: (s: Settings) => boolean, put: (d: Settings, v: boolean) => void, hint?: TKey, extra?: Partial<Item>): Item => ({
    words: hint ? [key, hint] : [key],
    render: () => <ToggleField label={t(key)} hint={hint ? t(hint) : undefined} checked={get(s)} onChange={(v) => set((d) => put(d, v))} />,
    ...extra,
  });

  return [
    {
      id: "general",
      items: [
        {
          words: ["general.language"],
          render: () => (
            <Field label={t("general.language")}>
              <Select
                label={t("general.language")}
                value={b.language}
                options={[
                  { value: "auto", label: t("general.languageAuto") },
                  { value: "en", label: "English" },
                  { value: "fr", label: "Français" },
                ]}
                onChange={(v) => set((d) => void (d.behavior.language = v))}
              />
            </Field>
          ),
        },
        toggle("general.launchAtLogin", (x) => x.behavior.launchAtLogin, (d, v) => (d.behavior.launchAtLogin = v)),
        toggle("general.startMinimized", (x) => x.behavior.startMinimized, (d, v) => (d.behavior.startMinimized = v)),
        ...(updater ? [toggle("general.checkUpdates", (x) => x.behavior.checkUpdates, (d, v) => (d.behavior.checkUpdates = v))] : []),
        { words: ["general.stats", "general.totalClicks", "general.streak"], render: () => <StatsCard /> },
        { words: ["general.about", "general.source"], render: () => <AboutCard /> },
      ],
    },
    {
      id: "behavior",
      items: [
        toggle("behavior.alwaysOnTop", (x) => x.behavior.alwaysOnTop, (d, v) => (d.behavior.alwaysOnTop = v)),
        toggle("behavior.minimizeToTray", (x) => x.behavior.minimizeToTray, (d, v) => (d.behavior.minimizeToTray = v)),
        toggle("behavior.closeToTray", (x) => x.behavior.closeToTray, (d, v) => (d.behavior.closeToTray = v)),
        toggle("behavior.rememberPosition", (x) => x.behavior.rememberWindowPosition, (d, v) => (d.behavior.rememberWindowPosition = v)),
        toggle("behavior.showStopReason", (x) => x.behavior.showStopReason, (d, v) => (d.behavior.showStopReason = v)),
        toggle("behavior.stopOverlay", (x) => x.behavior.stopOverlay, (d, v) => (d.behavior.stopOverlay = v)),
        {
          words: ["behavior.advancedPages"],
          render: () => (
            <ToggleField
              label={t("behavior.advancedPages")}
              checked={b.advancedEnabled}
              onChange={(v) => set((d) => void (d.behavior.advancedEnabled = v))}
            />
          ),
        },
        ...(caps?.hideFromCapture ? [toggle("behavior.hideFromCapture", (x) => x.behavior.hideFromCapture, (d, v) => (d.behavior.hideFromCapture = v))] : []),
        ...(isWindows
          ? [
              toggle("behavior.elevationNotice", (x) => x.behavior.elevationNotice, (d, v) => (d.behavior.elevationNotice = v)),
              toggle("behavior.alwaysAdmin", (x) => x.behavior.alwaysRunAsAdmin, (d, v) => (d.behavior.alwaysRunAsAdmin = v), "behavior.alwaysAdminHint"),
            ]
          : []),
      ],
    },
    {
      id: "appearance",
      items: [
        {
          column: 1,
          words: ["appearance.theme", "appearance.dark", "appearance.light"],
          render: () => (
            <Field label={t("appearance.theme")}>
              <Segmented
                label={t("appearance.theme")}
                value={a.theme}
                options={[
                  { value: "dark", label: t("appearance.dark") },
                  { value: "light", label: t("appearance.light") },
                  ...(a.profiles.length ? [{ value: "profile" as const, label: t("appearance.profile") }] : []),
                ]}
                onChange={(v) =>
                  set((d) => {
                    d.appearance.theme = v;
                    if (v === "profile" && !d.appearance.profiles.some((p) => p.id === d.appearance.activeProfile)) {
                      d.appearance.activeProfile = d.appearance.profiles[0]?.id ?? "";
                    }
                  })
                }
              />
            </Field>
          ),
        },
        { column: 1, words: ["appearance.accent"], render: () => <Field label={t("appearance.accent")} inline={false}><AccentPicker /></Field> },
        {
          column: 1,
          words: ["appearance.radius"],
          render: () => (
            <Field label={t("appearance.radius")}>
              <Slider label={t("appearance.radius")} value={a.radius} min={0} max={24} format={(v) => `${v} px`} onChange={(v) => set((d) => void (d.appearance.radius = v))} />
            </Field>
          ),
        },
        {
          column: 1,
          words: ["appearance.uiScale"],
          render: () => (
            <Field label={t("appearance.uiScale")}>
              <Slider label={t("appearance.uiScale")} value={a.uiScale} min={50} max={200} step={5} format={(v) => `${v} %`} onChange={(v) => set((d) => void (d.appearance.uiScale = v))} />
            </Field>
          ),
        },
        {
          column: 1,
          words: ["appearance.font", "appearance.titleFont"],
          render: () => (
            <>
              <Field label={t("appearance.font")}>
                <Select
                  label={t("appearance.font")}
                  value={a.font}
                  options={[
                    { value: "inter", label: t("appearance.fontInter") },
                    { value: "system", label: t("appearance.fontSystem") },
                    { value: "rounded", label: t("appearance.fontRounded") },
                    { value: "mono", label: t("appearance.fontMono") },
                  ]}
                  onChange={(v) => set((d) => void (d.appearance.font = v))}
                />
              </Field>
              <Field label={t("appearance.titleFont")}>
                <Select
                  label={t("appearance.titleFont")}
                  value={a.titleFont}
                  options={[
                    { value: "default", label: t("appearance.titleDefault") },
                    { value: "fancy", label: t("appearance.titleFancy") },
                    { value: "serif", label: t("appearance.titleSerif") },
                    { value: "mono", label: t("appearance.titleMono") },
                  ]}
                  onChange={(v) => set((d) => void (d.appearance.titleFont = v))}
                />
              </Field>
            </>
          ),
        },
        { column: 2, words: ["appearance.look", "appearance.image", "appearance.windowOpacity", "appearance.perPage"], render: () => <LookEditor /> },
        {
          column: 2,
          words: ["appearance.effects", "appearance.snow", "appearance.reduceMotion", "appearance.tintIcon"],
          render: () => (
            <Card title={t("appearance.effects")}>
              <ToggleField label={t("appearance.snow")} checked={a.snow} onChange={(v) => set((d) => void (d.appearance.snow = v))} />
              {a.snow && (
                <>
                  <Field label={t("appearance.snowAmount")}>
                    <Slider label={t("appearance.snowAmount")} value={a.snowAmount} min={5} max={300} step={5} onChange={(v) => set((d) => void (d.appearance.snowAmount = v))} />
                  </Field>
                  <ToggleField label={t("appearance.snowPause")} checked={a.snowPauseUnfocused} onChange={(v) => set((d) => void (d.appearance.snowPauseUnfocused = v))} />
                </>
              )}
              <ToggleField label={t("appearance.reduceMotion")} checked={a.reduceMotion} onChange={(v) => set((d) => void (d.appearance.reduceMotion = v))} />
              <ToggleField label={t("appearance.tintIcon")} checked={a.tintAppIcon} onChange={(v) => set((d) => void (d.appearance.tintAppIcon = v))} />
            </Card>
          ),
        },
        {
          column: 1,
          words: ["appearance.statusBar"],
          render: () => (
            <Card title={t("appearance.statusBar")} aside={<Toggle label={t("appearance.statusBar")} checked={a.statusBar.enabled} onChange={(v) => set((d) => void (d.appearance.statusBar.enabled = v))} />} muted={!a.statusBar.enabled}>
              {(["showSound", "showPreset", "showScale", "showVersion"] as const).map((k) => (
                <ToggleField key={k} label={t(`appearance.${k}`)} checked={a.statusBar[k]} onChange={(v) => set((d) => void (d.appearance.statusBar[k] = v))} />
              ))}
            </Card>
          ),
        },
        { words: ["appearance.profiles"], render: () => <ProfilesCard /> },
      ],
    },
    {
      id: "indicator",
      items: [
        toggle("indicator.enabled", (x) => x.indicator.enabled, (d, v) => (d.indicator.enabled = v)),
        { words: ["indicator.preview"], render: () => <IndicatorPreview /> },
        {
          column: 1,
          words: ["indicator.position", "indicator.corner", "indicator.offsetX", "indicator.offsetY"],
          render: () => (
            <Card title={t("indicator.position")} muted={!i.enabled}>
              <Field label={t("indicator.corner")}>
                <Select
                  label={t("indicator.corner")}
                  value={i.corner}
                  options={[
                    { value: "top-left", label: t("safety.topLeft") },
                    { value: "top-right", label: t("safety.topRight") },
                    { value: "bottom-left", label: t("safety.bottomLeft") },
                    { value: "bottom-right", label: t("safety.bottomRight") },
                  ]}
                  onChange={(v) => set((d) => void (d.indicator.corner = v))}
                />
              </Field>
              <Field label={t("indicator.offsetX")}>
                <NumberInput label={t("indicator.offsetX")} value={i.offsetX} min={0} max={4000} suffix={t("common.px")} width={96} onChange={(v) => set((d) => void (d.indicator.offsetX = v))} />
              </Field>
              <Field label={t("indicator.offsetY")}>
                <NumberInput label={t("indicator.offsetY")} value={i.offsetY} min={0} max={4000} suffix={t("common.px")} width={96} onChange={(v) => set((d) => void (d.indicator.offsetY = v))} />
              </Field>
              <Field label={t("indicator.size")}>
                <Slider label={t("indicator.size")} value={i.size} min={16} max={128} onChange={(v) => set((d) => void (d.indicator.size = v))} format={(v) => `${v} px`} />
              </Field>
            </Card>
          ),
        },
        {
          column: 2,
          words: ["indicator.style", "indicator.color", "indicator.background", "indicator.flash", "indicator.countdown"],
          render: () => (
            <Card title={t("indicator.style")} muted={!i.enabled}>
              <Field label={t("indicator.color")}>
                <div className="inline-controls">
                  <Select
                    label={t("indicator.color")}
                    value={i.color}
                    options={[
                      { value: "theme", label: t("indicator.colorTheme") },
                      { value: "black", label: t("indicator.colorBlack") },
                      { value: "white", label: t("indicator.colorWhite") },
                      { value: "custom", label: t("indicator.colorCustom") },
                    ]}
                    onChange={(v) => set((d) => void (d.indicator.color = v))}
                  />
                  {i.color === "custom" && <ColorInput label={t("indicator.colorCustom")} value={i.customColor} onChange={(v) => set((d) => void (d.indicator.customColor = v))} />}
                </div>
              </Field>
              <Field label={t("indicator.background")}>
                <Segmented
                  size="sm"
                  label={t("indicator.background")}
                  value={i.background}
                  options={[
                    { value: "off", label: t("indicator.bgOff") },
                    { value: "card", label: t("indicator.bgCard") },
                    { value: "shadow", label: t("indicator.bgShadow") },
                  ]}
                  onChange={(v) => set((d) => void (d.indicator.background = v))}
                />
              </Field>
              {i.background !== "off" && (
                <Field label={t("indicator.backgroundStrength")}>
                  <Slider label={t("indicator.backgroundStrength")} value={i.backgroundStrength} min={0} max={100} format={(v) => `${v} %`} onChange={(v) => set((d) => void (d.indicator.backgroundStrength = v))} />
                </Field>
              )}
              <ToggleField label={t("indicator.flash")} checked={i.flash} onChange={(v) => set((d) => void (d.indicator.flash = v))} />
              {i.flash && (
                <Field label={t("indicator.flashDim")}>
                  <Slider label={t("indicator.flashDim")} value={i.flashDim} min={0} max={100} format={(v) => `${v} %`} onChange={(v) => set((d) => void (d.indicator.flashDim = v))} />
                </Field>
              )}
              <ToggleField label={t("indicator.countdown")} checked={i.countdown} onChange={(v) => set((d) => void (d.indicator.countdown = v))} />
              {i.countdown && (
                <Field label={t("indicator.countdownStyle")}>
                  <Segmented
                    size="sm"
                    label={t("indicator.countdownStyle")}
                    value={i.countdownStyle}
                    options={[
                      { value: "plain", label: t("indicator.plain") },
                      { value: "words", label: t("indicator.words") },
                      { value: "short", label: t("indicator.short") },
                    ]}
                    onChange={(v) => set((d) => void (d.indicator.countdownStyle = v))}
                  />
                </Field>
              )}
            </Card>
          ),
        },
      ],
    },
    {
      id: "sounds",
      items: [
        toggle("sounds.muted", (x) => x.sounds.muted, (d, v) => (d.sounds.muted = v)),
        {
          words: ["sounds.volume"],
          render: () => (
            <Field label={t("sounds.volume")}>
              <Slider label={t("sounds.volume")} value={s.sounds.volume} min={0} max={100} format={(v) => `${v} %`} onChange={(v) => set((d) => void (d.sounds.volume = v))} />
            </Field>
          ),
        },
        {
          words: ["sounds.start", "sounds.stop", "sounds.click", "sounds.source"],
          render: () => (
            <Card muted={s.sounds.muted}>
              <SoundRow slot="start" label={t("sounds.start")} />
              <SoundRow slot="stop" label={t("sounds.stop")} />
              <SoundRow slot="click" label={t("sounds.click")} />
            </Card>
          ),
        },
        toggle("sounds.clickFast", (x) => x.sounds.clickFast, (d, v) => (d.sounds.clickFast = v)),
      ],
    },
    {
      id: "keybinds",
      intro: "keybinds.intro",
      items: [
        ...KEYBIND_KEYS.map(
          (k, n): Item => ({
            column: n < KEYBIND_KEYS.length / 2 ? 1 : 2,
            words: [`keybinds.${k}` as TKey],
            render: () => (
              <Field label={t(`keybinds.${k}` as TKey)}>
                <KeyCapture compact allowMouse={false} label={t(`keybinds.${k}` as TKey)} placeholder={t("common.none")} value={s.hotkeys.keybinds[k]} onChange={(v) => set((d) => void (d.hotkeys.keybinds[k] = v))} />
              </Field>
            ),
          }),
        ),
      ],
    },
    { id: "apps", items: [{ words: ["settings.apps", "apps.whitelist", "apps.blacklist"], render: () => <AppsCard /> }] },
    { id: "presets", items: [{ words: ["settings.presets", "presets.create"], render: () => <PresetsCard /> }] },
    {
      id: "maintenance",
      items: [
        { words: ["maintenance.permissions", "maintenance.installRule"], render: () => <PermissionsCard /> },
        {
          words: ["maintenance.settings", "maintenance.export", "maintenance.import", "maintenance.reset"],
          render: () => (
            <Card title={t("maintenance.settings")}>
              <div className="inline-controls wrap">
                <Button
                  onClick={async () => {
                    const path = await save({ defaultPath: "settings.json", filters: [{ name: "JSON", extensions: ["json"] }] });
                    if (path) {
                      await api.exportSettings(path);
                      toast({ kind: "info", text: t("maintenance.saved") });
                    }
                  }}
                >
                  {t("maintenance.export")}
                </Button>
                <Button
                  onClick={async () => {
                    const path = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
                    if (typeof path !== "string") return;
                    try {
                      adoptSettings(await api.importSettings(path));
                      toast({ kind: "info", text: t("maintenance.imported") });
                    } catch {
                      toast({ kind: "error", text: t("maintenance.invalid") });
                    }
                  }}
                >
                  {t("maintenance.import")}
                </Button>
                <Button
                  kind="danger"
                  onClick={async () => {
                    if (await ask(t("maintenance.resetConfirm"), { kind: "warning" })) adoptSettings(await api.resetSettings());
                  }}
                >
                  {t("maintenance.reset")}
                </Button>
              </div>
            </Card>
          ),
        },
        {
          words: ["maintenance.folders", "maintenance.openConfig", "maintenance.openLogs"],
          render: () => (
            <Card title={t("maintenance.folders")}>
              <div className="inline-controls wrap">
                <Button onClick={() => void api.openFolder("config")}>
                  {t("maintenance.openConfig")}
                </Button>
                <Button onClick={() => void api.openFolder("logs")}>
                  {t("maintenance.openLogs")}
                </Button>
              </div>
            </Card>
          ),
        },
      ],
    },
    {
      id: "developer",
      items: [
        { words: ["dev.live", "dev.measured"], render: () => <LiveMeter /> },
        { words: ["dev.benchmark"], render: () => <BenchmarkCard /> },
        { words: ["dev.system", "dev.backend", "dev.limitations", "dev.logFile"], render: () => <SystemCard /> },
      ],
    },
  ];
}

export function SettingsPage() {
  const { t } = useLocale();
  const sections = useSections();
  const [current, setCurrent] = useState<SectionId>("general");
  const [query, setQuery] = useState("");
  const q = query.trim().toLowerCase();

  const matches = useMemo(() => {
    if (!q) return null;
    return sections
      .map((section) => ({
        section,
        items: section.items.filter(
          (item) => t(`settings.${section.id}` as TKey).toLowerCase().includes(q) || item.words.some((w) => t(w).toLowerCase().includes(q)),
        ),
      }))
      .filter((m) => m.items.length > 0);
  }, [q, sections, t]);

  const section = sections.find((s) => s.id === current);

  return (
    <div className="settings">
      <aside className="settings-nav">
        <label className="search">
          <Icon name="search" size={15} />
          <input type="search" value={query} placeholder={t("settings.search")} aria-label={t("settings.search")} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <nav>
          {sections.map((s) => (
            <button
              key={s.id}
              type="button"
              className={`settings-link${!q && current === s.id ? " active" : ""}`}
              onClick={() => {
                setQuery("");
                setCurrent(s.id);
              }}
            >
              {t(`settings.${s.id}` as TKey)}
            </button>
          ))}
        </nav>
      </aside>
      <div className="settings-body page-body" key={q ? "search" : current}>
        {matches ? (
          <div className="settings-results">
            {matches.length === 0 && <p className="empty">{t("settings.noResults", { query })}</p>}
            {matches.map((m) => (
              <div key={m.section.id} className="search-group">
                <h4>{t(`settings.${m.section.id}` as TKey)}</h4>
                {m.items.map(renderItem)}
              </div>
            ))}
          </div>
        ) : (
          section && (
            <>
              <h2 className="settings-title">{t(`settings.${section.id}` as TKey)}</h2>
              {section.intro && <p className="muted">{t(section.intro)}</p>}
              <Arranged items={section.items} />
            </>
          )
        )}
      </div>
    </div>
  );
}
