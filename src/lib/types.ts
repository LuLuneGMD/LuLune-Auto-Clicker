// Mirrors the Rust settings (crates/core/src/settings.rs, camelCase JSON).
// src/test/default-settings.json is generated from Rust and checked by a Rust
// test, so the two sides cannot drift apart silently.

export type RateMode = "rate" | "interval";
export type RateUnit = "s" | "m" | "h" | "d";
export type InputKind = "mouse" | "keyboard";
export type MouseButton = "left" | "middle" | "right";
export type Activation = "toggle" | "hold";
export type DutyMode = "click" | "hold";
export type TimeUnit = "s" | "m" | "h";
export type ProcessMode = "whitelist" | "blacklist";
export type ZoneAction = "stop" | "pause" | "start";
export type Panel = "simple" | "advanced" | "zones" | "points";
export type Page = Panel | "settings";
export type Theme = "dark" | "light" | "profile";
export type FontChoice = "inter" | "system" | "rounded" | "mono";
export type TitleFont = "default" | "fancy" | "serif" | "mono";
export type Corner = "top-right" | "top-left" | "bottom-right" | "bottom-left";
export type IndicatorColor = "theme" | "black" | "white" | "custom";
export type CountdownStyle = "plain" | "words" | "short";
export type IndicatorBackground = "off" | "card" | "shadow";
export type MasterMode = "toggle" | "hold";
export type Language = "auto" | "en" | "fr";

export interface Cadence {
  mode: RateMode;
  rate: number;
  unit: RateUnit;
  intervalMs: number;
  extendedLimit: boolean;
}

export interface InputSettings {
  kind: InputKind;
  button: MouseButton;
  key: string;
  uppercase: boolean;
}

export interface Timing {
  dutyEnabled: boolean;
  dutyPercent: number;
  dutyMode: DutyMode;
  randomizeEnabled: boolean;
  randomizePercent: number;
  doubleClick: boolean;
}

export interface Limits {
  clicksEnabled: boolean;
  clicks: number;
  timeEnabled: boolean;
  time: number;
  timeUnit: TimeUnit;
}

export interface Edges {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

export interface Corners {
  topLeft: number;
  topRight: number;
  bottomLeft: number;
  bottomRight: number;
}

export interface ProcessRule {
  name: string;
  enabled: boolean;
}

export interface Failsafe {
  cornersEnabled: boolean;
  corners: Corners;
  edgesEnabled: boolean;
  edges: Edges;
  taskSwitcher: boolean;
  processFilterEnabled: boolean;
  processMode: ProcessMode;
  processes: ProcessRule[];
}

export interface Zone {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  action: ZoneAction;
  enabled: boolean;
}

export interface ZoneSettings {
  enabled: boolean;
  list: Zone[];
}

export interface ClickPoint {
  id: string;
  name: string;
  x: number;
  y: number;
  clicks: number;
  radius: number;
}

export interface PointSettings {
  enabled: boolean;
  stopWhenComplete: boolean;
  list: ClickPoint[];
  newClicks: number;
  newRadius: number;
}

export interface Keybinds {
  showSimple: string;
  showAdvanced: string;
  showZones: string;
  showPoints: string;
  showSettings: string;
  toggleActivation: string;
  toggleInputKind: string;
  toggleDoubleClick: string;
  toggleDutyMode: string;
  toggleRandomize: string;
  toggleLimits: string;
  toggleCorners: string;
  toggleEdges: string;
  toggleZones: string;
  togglePoints: string;
  toggleStopWhenComplete: string;
}

export interface HotkeySettings {
  activation: Activation;
  hotkey: string;
  strictModifiers: boolean;
  ignoreSynthetic: boolean;
  master: string;
  masterMode: MasterMode;
  keybinds: Keybinds;
}

export interface PageLook {
  image: string;
  imageOpacity: number;
  imageBlur: number;
  windowOpacity: number;
  panelOpacity: number;
  panelBlur: number;
}

export interface ThemeProfile {
  id: string;
  name: string;
  base: Theme;
  accent: string;
  tokens: Record<string, string>;
}

export interface StatusBar {
  enabled: boolean;
  showSound: boolean;
  showPreset: boolean;
  showScale: boolean;
  showVersion: boolean;
}

export interface Appearance {
  theme: Theme;
  accent: string;
  profiles: ThemeProfile[];
  activeProfile: string;
  radius: number;
  uiScale: number;
  font: FontChoice;
  titleFont: TitleFont;
  look: PageLook;
  perPageLook: boolean;
  pageLooks: Record<string, PageLook>;
  snow: boolean;
  snowAmount: number;
  snowPauseUnfocused: boolean;
  reduceMotion: boolean;
  tintAppIcon: boolean;
  statusBar: StatusBar;
}

export interface WindowPosition {
  x: number;
  y: number;
  valid: boolean;
}

export interface Behavior {
  panel: Panel;
  language: Language;
  advancedEnabled: boolean;
  alwaysOnTop: boolean;
  minimizeToTray: boolean;
  closeToTray: boolean;
  showStopReason: boolean;
  stopOverlay: boolean;
  rememberWindowPosition: boolean;
  windowPosition: WindowPosition;
  launchAtLogin: boolean;
  startMinimized: boolean;
  onboardingDone: boolean;
  elevationNotice: boolean;
  checkUpdates: boolean;
  alwaysRunAsAdmin: boolean;
  hideFromCapture: boolean;
  supportReminders: boolean;
  supportMilestoneClicks: number;
  supportMilestoneSeconds: number;
}

export interface Indicator {
  enabled: boolean;
  corner: Corner;
  color: IndicatorColor;
  customColor: string;
  size: number;
  offsetX: number;
  offsetY: number;
  flash: boolean;
  flashDim: number;
  countdown: boolean;
  countdownStyle: CountdownStyle;
  background: IndicatorBackground;
  backgroundStrength: number;
}

export interface SoundSlot {
  enabled: boolean;
  source: string;
  volume: number;
  trimStartMs: number;
  trimEndMs: number;
}

export interface Sounds {
  muted: boolean;
  volume: number;
  start: SoundSlot;
  stop: SoundSlot;
  click: SoundSlot;
  clickFast: boolean;
  recent: string[];
}

export interface PresetSnapshot {
  cadence: Cadence;
  input: InputSettings;
  timing: Timing;
  limits: Limits;
  activation: Activation;
  failsafe: Failsafe;
  zones: ZoneSettings;
  points: PointSettings;
}

export interface Preset {
  id: string;
  name: string;
  createdAt: number;
  updatedAt: number;
  snapshot: PresetSnapshot;
}

export interface Settings {
  version: number;
  cadence: Cadence;
  input: InputSettings;
  timing: Timing;
  limits: Limits;
  failsafe: Failsafe;
  zones: ZoneSettings;
  points: PointSettings;
  hotkeys: HotkeySettings;
  appearance: Appearance;
  behavior: Behavior;
  indicator: Indicator;
  sounds: Sounds;
  presets: Preset[];
  activePreset: string | null;
}

// -- backend state ----------------------------------------------------------

export type Permission = "accessibility" | "inputMonitoring" | "inputDevices";

export interface Capabilities {
  backend: "windows" | "macos" | "x11" | "wayland";
  os: "windows" | "macos" | "linux";
  cursorPosition: boolean;
  foregroundApp: boolean;
  elevation: boolean;
  hideFromCapture: boolean;
  tintedAppIcon: boolean;
  missingPermissions: Permission[];
  limitations: string[];
}

export interface RunState {
  running: boolean;
  origin: "ui" | "hotkey" | "tray" | "startZone" | null;
  zone: string | null;
  clicks: number;
  elapsed: number;
  paused: boolean;
  point: number | null;
}

export type StopReason =
  | { kind: "user" }
  | { kind: "clickLimit"; clicks: number }
  | { kind: "timeLimit"; seconds: number }
  | { kind: "corner" }
  | { kind: "edge" }
  | { kind: "zone"; name: string }
  | { kind: "leftStartZone"; name: string }
  | { kind: "taskSwitcher" }
  | { kind: "processNotAllowed"; name: string }
  | { kind: "processBlocked"; name: string }
  | { kind: "pointsComplete" }
  | { kind: "masterSwitchOff" }
  | { kind: "inputFailed"; detail: string }
  | { kind: "settingsChanged" }
  | { kind: "shutdown" };

export interface Stopped {
  reason: StopReason;
  message: string;
  clicks: number;
  elapsed: number;
  cps: number;
}

export interface BrandInfo {
  name: string;
  version: string;
  publisher: string;
  accent: string;
  website: string;
  repository: string;
  updater: boolean;
}

export interface Bootstrap {
  settings: Settings;
  capabilities: Capabilities;
  listenerError: string | null;
  brand: BrandInfo;
  run: RunState;
  master: boolean;
  paths: { config: string; logs: string; logFile: string; portable: boolean };
  firstRun: boolean;
  recovered: boolean;
  elevated: boolean;
  startPage: Page | null;
}

export interface Day {
  clicks: number;
  seconds: number;
  sessions: number;
}

export interface Session {
  started: number;
  seconds: number;
  clicks: number;
  requestedCps: number;
  stopReason: string;
}

export interface Stats {
  totalClicks: number;
  totalSeconds: number;
  totalSessions: number;
  longest: Session | null;
  fastestCps: number;
  firstUsed: number | null;
  days: Record<string, Day>;
  recent: Session[];
}

export interface StatsView {
  stats: Stats;
  today: string;
  series: [string, Day][];
  streak: number;
}

export interface BenchResult {
  requested: number;
  randomized: boolean;
  measured: number;
  errorPercent: number;
  lateP50Us: number | null;
  lateP99Us: number | null;
  cpuPercent: number;
  clicks: number;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface OverlayContext {
  view: "overlay";
  mode: "preview" | "zone" | "points";
  zoneId: string | null;
  origin: [number, number];
  logical: boolean;
  monitors: Rect[];
}

export type ViewContext = { view: "indicator" } | OverlayContext;
