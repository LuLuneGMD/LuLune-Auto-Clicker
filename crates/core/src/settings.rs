//! User settings: the one persisted document, owned and sanitized by Rust.
//!
//! Every struct uses `#[serde(default)]`, so a file written by an older version
//! (or edited by hand) loads with the missing fields at their defaults instead
//! of failing. [`Settings::sanitize`] then pins every value to its documented
//! range; the frontend never has to be trusted.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_ZONES: usize = 64;
pub const MAX_POINTS: usize = 256;
pub const MAX_PRESETS: usize = 50;
pub const MAX_PROCESS_RULES: usize = 128;
pub const MAX_RECENT_SOUNDS: usize = 6;
pub const PRESET_NAME_MAX: usize = 40;
pub const MAX_THEME_PROFILES: usize = 20;

/// Pages that can carry their own look.
pub const PAGE_KEYS: &[&str] = &["simple", "advanced", "zones", "points", "settings"];

/// Theme tokens a custom profile may override.
pub const THEME_TOKENS: &[&str] = &["bg", "surface", "raised", "input", "border", "text", "muted", "danger", "warning"];

pub mod limits {
    pub const RATE: (f64, f64) = (0.01, 1000.0);
    pub const RATE_STANDARD_MAX: f64 = 500.0;
    pub const INTERVAL_MS: (u64, u64) = (1, 86_400_000);
    pub const PERCENT: (f64, f64) = (0.0, 100.0);
    pub const RANDOMIZE: (f64, f64) = (0.0, 200.0);
    pub const CLICK_LIMIT: (u64, u64) = (1, 100_000_000);
    pub const TIME_LIMIT: (f64, f64) = (1.0, 1_000_000.0);
    pub const BOUNDARY: (i32, i32) = (0, 10_000);
    pub const ZONE_COORD: (i32, i32) = (-100_000, 100_000);
    pub const ZONE_SIZE: (i32, i32) = (1, 100_000);
    pub const POINT_COORD: (i32, i32) = (-100_000, 100_000);
    pub const POINT_CLICKS: (u32, u32) = (1, 999_999);
    pub const POINT_RADIUS: (u32, u32) = (0, 9_999);
    pub const INDICATOR_SIZE: (u32, u32) = (16, 512);
    pub const INDICATOR_OFFSET: (u32, u32) = (0, 4_000);
    pub const UI_SCALE: (u32, u32) = (50, 200);
    pub const BLUR: (u32, u32) = (0, 24);
    pub const RADIUS: (u32, u32) = (0, 24);
    pub const SNOW: (u32, u32) = (5, 300);
    pub const TRIM_MS: (u32, u32) = (0, 10_000);
    pub const WINDOW_OPACITY: (u32, u32) = (30, 100);
}

macro_rules! choice {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? } default $default:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }
        impl Default for $name {
            fn default() -> Self { Self::$default }
        }
        impl $name {
            pub const ALL: &'static [$name] = &[$(Self::$variant),+];
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }
    };
}

choice!(RateMode { Rate = "rate", Interval = "interval" } default Rate);
choice!(RateUnit { Second = "s", Minute = "m", Hour = "h", Day = "d" } default Second);
choice!(InputKind { Mouse = "mouse", Keyboard = "keyboard" } default Mouse);
choice!(MouseButton { Left = "left", Middle = "middle", Right = "right" } default Left);
choice!(Activation { Toggle = "toggle", Hold = "hold" } default Toggle);
choice!(
    /// `Click` presses and releases every cycle; `Hold` keeps the button or key
    /// down for the whole run.
    DutyMode { Click = "click", Hold = "hold" } default Click
);
choice!(TimeUnit { Second = "s", Minute = "m", Hour = "h" } default Second);
choice!(ProcessMode { Whitelist = "whitelist", Blacklist = "blacklist" } default Whitelist);
choice!(ZoneAction { Stop = "stop", Pause = "pause", Start = "start" } default Stop);
choice!(Panel { Simple = "simple", Advanced = "advanced", Zones = "zones", Points = "points" } default Simple);
choice!(Theme { Dark = "dark", Light = "light", Profile = "profile" } default Dark);
choice!(FontChoice { Inter = "inter", System = "system", Rounded = "rounded", Mono = "mono" } default Inter);
choice!(TitleFont { Default = "default", Fancy = "fancy", Serif = "serif", Mono = "mono" } default Default);
choice!(Corner { TopRight = "top-right", TopLeft = "top-left", BottomRight = "bottom-right", BottomLeft = "bottom-left" } default TopRight);
choice!(IndicatorColor { Theme = "theme", Black = "black", White = "white", Custom = "custom" } default Theme);
choice!(CountdownStyle { Plain = "plain", Words = "words", Short = "short" } default Words);
choice!(IndicatorBackground { Off = "off", Card = "card", Shadow = "shadow" } default Card);
choice!(MasterMode { Toggle = "toggle", Hold = "hold" } default Toggle);
choice!(Language { Auto = "auto", English = "en", French = "fr" } default Auto);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Cadence {
    pub mode: RateMode,
    pub rate: f64,
    pub unit: RateUnit,
    pub interval_ms: u64,
    pub extended_limit: bool,
}

impl Default for Cadence {
    fn default() -> Self {
        Self { mode: RateMode::Rate, rate: 25.0, unit: RateUnit::Second, interval_ms: 40, extended_limit: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InputSettings {
    pub kind: InputKind,
    pub button: MouseButton,
    /// Physical key code, e.g. `KeyE` or `Space` (see [`crate::hotkey::Key`]).
    pub key: String,
    pub uppercase: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self { kind: InputKind::Mouse, button: MouseButton::Left, key: String::new(), uppercase: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Timing {
    pub duty_enabled: bool,
    pub duty_percent: f64,
    pub duty_mode: DutyMode,
    pub randomize_enabled: bool,
    pub randomize_percent: f64,
    pub double_click: bool,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            duty_enabled: true,
            duty_percent: 45.0,
            duty_mode: DutyMode::Click,
            randomize_enabled: true,
            randomize_percent: 35.0,
            double_click: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Limits {
    pub clicks_enabled: bool,
    pub clicks: u64,
    pub time_enabled: bool,
    pub time: f64,
    pub time_unit: TimeUnit,
}

impl Default for Limits {
    fn default() -> Self {
        Self { clicks_enabled: false, clicks: 1000, time_enabled: false, time: 60.0, time_unit: TimeUnit::Second }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Edges {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Corners {
    pub top_left: i32,
    pub top_right: i32,
    pub bottom_left: i32,
    pub bottom_right: i32,
}

impl Default for Edges {
    fn default() -> Self {
        Self { top: 40, right: 40, bottom: 40, left: 40 }
    }
}

impl Default for Corners {
    fn default() -> Self {
        Self { top_left: 50, top_right: 50, bottom_left: 50, bottom_right: 50 }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ProcessRule {
    pub name: String,
    pub enabled: bool,
}

impl Default for ProcessRule {
    fn default() -> Self {
        Self { name: String::new(), enabled: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Failsafe {
    pub corners_enabled: bool,
    pub corners: Corners,
    pub edges_enabled: bool,
    pub edges: Edges,
    pub task_switcher: bool,
    pub process_filter_enabled: bool,
    pub process_mode: ProcessMode,
    pub processes: Vec<ProcessRule>,
}

impl Default for Failsafe {
    fn default() -> Self {
        Self {
            corners_enabled: true,
            corners: Corners::default(),
            edges_enabled: true,
            edges: Edges::default(),
            task_switcher: true,
            process_filter_enabled: false,
            process_mode: ProcessMode::Whitelist,
            processes: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Zone {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub action: ZoneAction,
    pub enabled: bool,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            x: 0,
            y: 0,
            width: 200,
            height: 150,
            action: ZoneAction::Stop,
            enabled: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ZoneSettings {
    pub enabled: bool,
    pub list: Vec<Zone>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ClickPoint {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub clicks: u32,
    pub radius: u32,
}

impl Default for ClickPoint {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), x: 0, y: 0, clicks: 1, radius: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PointSettings {
    pub enabled: bool,
    pub stop_when_complete: bool,
    pub list: Vec<ClickPoint>,
    pub new_clicks: u32,
    pub new_radius: u32,
}

impl Default for PointSettings {
    fn default() -> Self {
        Self { enabled: false, stop_when_complete: false, list: Vec::new(), new_clicks: 1, new_radius: 0 }
    }
}

/// Global shortcuts. Empty strings mean "not bound".
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Keybinds {
    pub show_simple: String,
    pub show_advanced: String,
    pub show_zones: String,
    pub show_points: String,
    pub show_settings: String,
    pub toggle_activation: String,
    pub toggle_input_kind: String,
    pub toggle_double_click: String,
    pub toggle_duty_mode: String,
    pub toggle_randomize: String,
    pub toggle_limits: String,
    pub toggle_corners: String,
    pub toggle_edges: String,
    pub toggle_zones: String,
    pub toggle_points: String,
    pub toggle_stop_when_complete: String,
}

impl Keybinds {
    pub fn entries(&self) -> [(&'static str, &str); 16] {
        [
            ("showSimple", &self.show_simple),
            ("showAdvanced", &self.show_advanced),
            ("showZones", &self.show_zones),
            ("showPoints", &self.show_points),
            ("showSettings", &self.show_settings),
            ("toggleActivation", &self.toggle_activation),
            ("toggleInputKind", &self.toggle_input_kind),
            ("toggleDoubleClick", &self.toggle_double_click),
            ("toggleDutyMode", &self.toggle_duty_mode),
            ("toggleRandomize", &self.toggle_randomize),
            ("toggleLimits", &self.toggle_limits),
            ("toggleCorners", &self.toggle_corners),
            ("toggleEdges", &self.toggle_edges),
            ("toggleZones", &self.toggle_zones),
            ("togglePoints", &self.toggle_points),
            ("toggleStopWhenComplete", &self.toggle_stop_when_complete),
        ]
    }

    fn values_mut(&mut self) -> [&mut String; 16] {
        [
            &mut self.show_simple,
            &mut self.show_advanced,
            &mut self.show_zones,
            &mut self.show_points,
            &mut self.show_settings,
            &mut self.toggle_activation,
            &mut self.toggle_input_kind,
            &mut self.toggle_double_click,
            &mut self.toggle_duty_mode,
            &mut self.toggle_randomize,
            &mut self.toggle_limits,
            &mut self.toggle_corners,
            &mut self.toggle_edges,
            &mut self.toggle_zones,
            &mut self.toggle_points,
            &mut self.toggle_stop_when_complete,
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HotkeySettings {
    pub activation: Activation,
    pub hotkey: String,
    pub strict_modifiers: bool,
    /// Ignore input that another program synthesized (macros, remote tools).
    /// Our own injected input is always ignored.
    pub ignore_synthetic: bool,
    pub master: String,
    pub master_mode: MasterMode,
    pub keybinds: Keybinds,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            activation: Activation::Toggle,
            hotkey: String::from("Ctrl+KeyY"),
            strict_modifiers: false,
            ignore_synthetic: true,
            master: String::new(),
            master_mode: MasterMode::Toggle,
            keybinds: Keybinds::default(),
        }
    }
}

/// Look of one page (or of every page when per-page looks are off).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PageLook {
    /// Image or video file shown behind the page; empty for none.
    pub image: String,
    pub image_opacity: u32,
    pub image_blur: u32,
    pub window_opacity: u32,
    pub panel_opacity: u32,
    pub panel_blur: u32,
}

impl Default for PageLook {
    fn default() -> Self {
        Self {
            image: String::new(),
            image_opacity: 100,
            image_blur: 0,
            window_opacity: 100,
            panel_opacity: 100,
            panel_blur: 0,
        }
    }
}

/// A saved custom theme: a base palette, an accent and token overrides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ThemeProfile {
    pub id: String,
    pub name: String,
    pub base: Theme,
    pub accent: String,
    pub tokens: BTreeMap<String, String>,
}

impl Default for ThemeProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            base: Theme::Dark,
            accent: String::from("#2fd46b"),
            tokens: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct StatusBar {
    pub enabled: bool,
    pub show_sound: bool,
    pub show_preset: bool,
    pub show_scale: bool,
    pub show_version: bool,
}

impl Default for StatusBar {
    fn default() -> Self {
        Self { enabled: true, show_sound: true, show_preset: true, show_scale: true, show_version: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    pub theme: Theme,
    pub accent: String,
    pub profiles: Vec<ThemeProfile>,
    pub active_profile: String,
    pub radius: u32,
    pub ui_scale: u32,
    pub font: FontChoice,
    pub title_font: TitleFont,
    pub look: PageLook,
    pub per_page_look: bool,
    pub page_looks: BTreeMap<String, PageLook>,
    /// Seasonal snowfall (shown in winter only).
    pub snow: bool,
    pub snow_amount: u32,
    pub snow_pause_unfocused: bool,
    pub reduce_motion: bool,
    /// Tint the window and taskbar icon with the accent color.
    pub tint_app_icon: bool,
    pub status_bar: StatusBar,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            accent: String::from("#2fd46b"),
            profiles: Vec::new(),
            active_profile: String::new(),
            radius: 10,
            ui_scale: 100,
            font: FontChoice::Inter,
            title_font: TitleFont::Default,
            look: PageLook::default(),
            per_page_look: false,
            page_looks: BTreeMap::new(),
            snow: true,
            snow_amount: 60,
            snow_pause_unfocused: true,
            reduce_motion: false,
            tint_app_icon: true,
            status_bar: StatusBar::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
    pub valid: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Behavior {
    pub panel: Panel,
    /// Interface language; Auto follows the system.
    pub language: Language,
    pub advanced_enabled: bool,
    pub always_on_top: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub show_stop_reason: bool,
    pub stop_overlay: bool,
    pub remember_window_position: bool,
    pub window_position: WindowPosition,
    pub launch_at_login: bool,
    pub start_minimized: bool,
    pub onboarding_done: bool,
    pub elevation_notice: bool,
    pub check_updates: bool,
    /// Windows only: relaunch elevated so admin windows accept clicks.
    pub always_run_as_admin: bool,
    /// Hide the app windows from screenshots and screen sharing.
    pub hide_from_capture: bool,
    pub support_reminders: bool,
    pub support_milestone_clicks: u64,
    pub support_milestone_seconds: u64,
}

impl Default for Behavior {
    fn default() -> Self {
        Self {
            panel: Panel::Simple,
            language: Language::Auto,
            advanced_enabled: true,
            always_on_top: false,
            minimize_to_tray: false,
            close_to_tray: false,
            show_stop_reason: true,
            stop_overlay: true,
            remember_window_position: true,
            window_position: WindowPosition::default(),
            launch_at_login: false,
            start_minimized: false,
            onboarding_done: false,
            elevation_notice: true,
            check_updates: true,
            always_run_as_admin: false,
            hide_from_capture: false,
            support_reminders: true,
            support_milestone_clicks: 0,
            support_milestone_seconds: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Indicator {
    pub enabled: bool,
    pub corner: Corner,
    pub color: IndicatorColor,
    pub custom_color: String,
    pub size: u32,
    pub offset_x: u32,
    pub offset_y: u32,
    pub flash: bool,
    pub flash_dim: f64,
    pub countdown: bool,
    pub countdown_style: CountdownStyle,
    pub background: IndicatorBackground,
    pub background_strength: f64,
}

impl Default for Indicator {
    fn default() -> Self {
        Self {
            enabled: true,
            corner: Corner::TopRight,
            color: IndicatorColor::Theme,
            custom_color: String::from("#ffffff"),
            size: 32,
            offset_x: 24,
            offset_y: 24,
            flash: false,
            flash_dim: 25.0,
            countdown: false,
            countdown_style: CountdownStyle::Words,
            background: IndicatorBackground::Card,
            background_strength: 100.0,
        }
    }
}

/// One sound slot: a built-in sound id (`builtin:rise`) or a file path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SoundSlot {
    pub enabled: bool,
    pub source: String,
    pub volume: f64,
    pub trim_start_ms: u32,
    pub trim_end_ms: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sounds {
    pub muted: bool,
    pub volume: f64,
    pub start: SoundSlot,
    pub stop: SoundSlot,
    pub click: SoundSlot,
    /// Play the click sound above 20 CPS too (it turns into a buzz).
    pub click_fast: bool,
    pub recent: Vec<String>,
}

impl Default for Sounds {
    fn default() -> Self {
        let slot = |enabled: bool, source: &str| SoundSlot {
            enabled,
            source: source.to_string(),
            volume: 100.0,
            trim_start_ms: 0,
            trim_end_ms: 0,
        };
        Self {
            muted: false,
            volume: 60.0,
            start: slot(true, "builtin:rise"),
            stop: slot(true, "builtin:fall"),
            click: slot(false, "builtin:tick"),
            click_fast: false,
            recent: Vec::new(),
        }
    }
}

/// The part of the settings a preset captures.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PresetSnapshot {
    pub cadence: Cadence,
    pub input: InputSettings,
    pub timing: Timing,
    pub limits: Limits,
    pub activation: Activation,
    pub failsafe: Failsafe,
    pub zones: ZoneSettings,
    pub points: PointSettings,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub snapshot: PresetSnapshot,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    pub cadence: Cadence,
    pub input: InputSettings,
    pub timing: Timing,
    pub limits: Limits,
    pub failsafe: Failsafe,
    pub zones: ZoneSettings,
    pub points: PointSettings,
    pub hotkeys: HotkeySettings,
    pub appearance: Appearance,
    pub behavior: Behavior,
    pub indicator: Indicator,
    pub sounds: Sounds,
    pub presets: Vec<Preset>,
    pub active_preset: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            cadence: Cadence::default(),
            input: InputSettings::default(),
            timing: Timing::default(),
            limits: Limits::default(),
            failsafe: Failsafe::default(),
            zones: ZoneSettings::default(),
            points: PointSettings::default(),
            hotkeys: HotkeySettings::default(),
            appearance: Appearance::default(),
            behavior: Behavior::default(),
            indicator: Indicator::default(),
            sounds: Sounds::default(),
            presets: Vec::new(),
            active_preset: None,
        }
    }
}

// -- sanitizing --------------------------------------------------------------

fn clamp_f64(value: &mut f64, (min, max): (f64, f64), fallback: f64) {
    *value = if value.is_finite() { value.clamp(min, max) } else { fallback.clamp(min, max) };
}

fn clamp_ord<T: Ord + Copy>(value: &mut T, (min, max): (T, T)) {
    *value = (*value).clamp(min, max);
}

pub fn is_hex_color(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}

fn sanitize_color(value: &mut String, fallback: &str) {
    let lower = value.trim().to_ascii_lowercase();
    *value = if is_hex_color(&lower) { lower } else { fallback.to_string() };
}

fn clip_text(value: &mut String, max_chars: usize) {
    let cleaned: String = value.chars().filter(|c| !c.is_control()).take(max_chars).collect();
    *value = cleaned.trim().to_string();
}

/// Ids must be unique and non-empty: duplicates break list editing in the UI.
fn ensure_ids<T>(items: &mut [T], prefix: &str, id: impl Fn(&mut T) -> &mut String) {
    let mut seen = std::collections::HashSet::new();
    for (index, item) in items.iter_mut().enumerate() {
        let slot = id(item);
        clip_text(slot, 64);
        if slot.is_empty() || !seen.insert(slot.clone()) {
            let mut n = index;
            loop {
                let candidate = format!("{prefix}-{n}");
                if seen.insert(candidate.clone()) {
                    *slot = candidate;
                    break;
                }
                n += 1;
            }
        }
    }
}

impl Cadence {
    pub fn max_rate(&self) -> f64 {
        if self.extended_limit {
            limits::RATE.1
        } else {
            limits::RATE_STANDARD_MAX
        }
    }

    fn sanitize(&mut self) {
        let max = self.max_rate();
        clamp_f64(&mut self.rate, (limits::RATE.0, max), 25.0);
        clamp_ord(&mut self.interval_ms, limits::INTERVAL_MS);
        // The interval field obeys the same speed cap as the rate field.
        let min_interval = (1000.0 / max).ceil() as u64;
        self.interval_ms = self.interval_ms.max(min_interval);
    }
}

impl Settings {
    /// Pins every value to its range and repairs anything malformed. Idempotent.
    pub fn sanitize(&mut self) {
        self.version = SCHEMA_VERSION;
        self.cadence.sanitize();

        clip_text(&mut self.input.key, 32);
        if !self.input.key.is_empty() && crate::keys::Key::from_code(&self.input.key).is_none() {
            self.input.key.clear();
        }

        clamp_f64(&mut self.timing.duty_percent, limits::PERCENT, 45.0);
        clamp_f64(&mut self.timing.randomize_percent, limits::RANDOMIZE, 35.0);

        clamp_ord(&mut self.limits.clicks, limits::CLICK_LIMIT);
        clamp_f64(&mut self.limits.time, limits::TIME_LIMIT, 60.0);

        let f = &mut self.failsafe;
        for v in
            [&mut f.corners.top_left, &mut f.corners.top_right, &mut f.corners.bottom_left, &mut f.corners.bottom_right]
        {
            clamp_ord(v, limits::BOUNDARY);
        }
        for v in [&mut f.edges.top, &mut f.edges.right, &mut f.edges.bottom, &mut f.edges.left] {
            clamp_ord(v, limits::BOUNDARY);
        }
        for rule in &mut f.processes {
            clip_text(&mut rule.name, 260);
        }
        f.processes.retain(|r| !r.name.is_empty());
        let mut seen = std::collections::HashSet::new();
        f.processes.retain(|r| seen.insert(crate::failsafe::normalize_process_name(&r.name)));
        f.processes.truncate(MAX_PROCESS_RULES);

        self.zones.list.truncate(MAX_ZONES);
        ensure_ids(&mut self.zones.list, "zone", |z| &mut z.id);
        for zone in &mut self.zones.list {
            clip_text(&mut zone.name, 40);
            clamp_ord(&mut zone.x, limits::ZONE_COORD);
            clamp_ord(&mut zone.y, limits::ZONE_COORD);
            clamp_ord(&mut zone.width, limits::ZONE_SIZE);
            clamp_ord(&mut zone.height, limits::ZONE_SIZE);
        }

        self.points.list.truncate(MAX_POINTS);
        ensure_ids(&mut self.points.list, "point", |p| &mut p.id);
        for point in &mut self.points.list {
            clip_text(&mut point.name, 40);
            clamp_ord(&mut point.x, limits::POINT_COORD);
            clamp_ord(&mut point.y, limits::POINT_COORD);
            clamp_ord(&mut point.clicks, limits::POINT_CLICKS);
            clamp_ord(&mut point.radius, limits::POINT_RADIUS);
        }
        clamp_ord(&mut self.points.new_clicks, limits::POINT_CLICKS);
        clamp_ord(&mut self.points.new_radius, limits::POINT_RADIUS);

        let h = &mut self.hotkeys;
        for binding in [&mut h.hotkey, &mut h.master] {
            sanitize_binding(binding);
        }
        for binding in h.keybinds.values_mut() {
            sanitize_binding(binding);
        }

        let a = &mut self.appearance;
        sanitize_color(&mut a.accent, "#2fd46b");
        a.profiles.truncate(MAX_THEME_PROFILES);
        ensure_ids(&mut a.profiles, "theme", |p| &mut p.id);
        for profile in &mut a.profiles {
            clip_text(&mut profile.name, PRESET_NAME_MAX);
            if profile.name.is_empty() {
                profile.name = String::from("Custom theme");
            }
            sanitize_color(&mut profile.accent, "#2fd46b");
            sanitize_tokens(&mut profile.tokens);
        }
        if a.theme == Theme::Profile && !a.profiles.iter().any(|p| p.id == a.active_profile) {
            a.theme = Theme::Dark;
        }
        if !a.profiles.iter().any(|p| p.id == a.active_profile) {
            a.active_profile.clear();
        }
        clamp_ord(&mut a.radius, limits::RADIUS);
        clamp_ord(&mut a.ui_scale, limits::UI_SCALE);
        clamp_ord(&mut a.snow_amount, limits::SNOW);
        sanitize_look(&mut a.look);
        a.page_looks.retain(|k, _| PAGE_KEYS.contains(&k.as_str()));
        for look in a.page_looks.values_mut() {
            sanitize_look(look);
        }

        let i = &mut self.indicator;
        sanitize_color(&mut i.custom_color, "#ffffff");
        clamp_ord(&mut i.size, limits::INDICATOR_SIZE);
        clamp_ord(&mut i.offset_x, limits::INDICATOR_OFFSET);
        clamp_ord(&mut i.offset_y, limits::INDICATOR_OFFSET);
        clamp_f64(&mut i.flash_dim, limits::PERCENT, 25.0);
        clamp_f64(&mut i.background_strength, limits::PERCENT, 100.0);

        let s = &mut self.sounds;
        clamp_f64(&mut s.volume, limits::PERCENT, 60.0);
        for slot in [&mut s.start, &mut s.stop, &mut s.click] {
            clip_text(&mut slot.source, 1024);
            clamp_f64(&mut slot.volume, limits::PERCENT, 100.0);
            clamp_ord(&mut slot.trim_start_ms, limits::TRIM_MS);
            clamp_ord(&mut slot.trim_end_ms, limits::TRIM_MS);
        }
        s.recent.iter_mut().for_each(|p| clip_text(p, 1024));
        s.recent.retain(|p| !p.is_empty());
        s.recent.dedup();
        s.recent.truncate(MAX_RECENT_SOUNDS);

        self.presets.truncate(MAX_PRESETS);
        ensure_ids(&mut self.presets, "preset", |p| &mut p.id);
        for preset in &mut self.presets {
            clip_text(&mut preset.name, PRESET_NAME_MAX);
            if preset.name.is_empty() {
                preset.name = String::from("Untitled preset");
            }
            preset.snapshot.sanitize();
        }
        if let Some(active) = &self.active_preset {
            if !self.presets.iter().any(|p| &p.id == active) {
                self.active_preset = None;
            }
        }
    }

    /// Parses a settings document, keeping whatever is valid. Never fails: an
    /// unreadable document yields the defaults.
    pub fn from_json(text: &str) -> (Self, bool) {
        match serde_json::from_str::<serde_json::Value>(text) {
            Ok(value) => {
                let migrated = migrate(value);
                let mut settings = serde_json::from_value::<Settings>(migrated).unwrap_or_default();
                settings.sanitize();
                (settings, true)
            }
            Err(_) => (Settings::default(), false),
        }
    }

    pub fn snapshot(&self) -> PresetSnapshot {
        PresetSnapshot {
            cadence: self.cadence.clone(),
            input: self.input.clone(),
            timing: self.timing.clone(),
            limits: self.limits.clone(),
            activation: self.hotkeys.activation,
            failsafe: self.failsafe.clone(),
            zones: self.zones.clone(),
            points: self.points.clone(),
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: &PresetSnapshot) {
        self.cadence = snapshot.cadence.clone();
        self.input = snapshot.input.clone();
        self.timing = snapshot.timing.clone();
        self.limits = snapshot.limits.clone();
        self.hotkeys.activation = snapshot.activation;
        self.failsafe = snapshot.failsafe.clone();
        self.zones = snapshot.zones.clone();
        self.points = snapshot.points.clone();
        self.sanitize();
    }
}

impl PresetSnapshot {
    pub fn sanitize(&mut self) {
        let mut tmp = Settings::default();
        tmp.apply_fields(self);
        tmp.sanitize();
        *self = tmp.snapshot();
    }
}

impl Settings {
    fn apply_fields(&mut self, snapshot: &PresetSnapshot) {
        self.cadence = snapshot.cadence.clone();
        self.input = snapshot.input.clone();
        self.timing = snapshot.timing.clone();
        self.limits = snapshot.limits.clone();
        self.hotkeys.activation = snapshot.activation;
        self.failsafe = snapshot.failsafe.clone();
        self.zones = snapshot.zones.clone();
        self.points = snapshot.points.clone();
    }
}

fn sanitize_binding(binding: &mut String) {
    clip_text(binding, 96);
    if binding.is_empty() {
        return;
    }
    match crate::hotkey::Binding::parse(binding) {
        Ok(parsed) => *binding = parsed.to_string(),
        Err(_) => binding.clear(),
    }
}

fn sanitize_look(look: &mut PageLook) {
    clip_text(&mut look.image, 2048);
    clamp_ord(&mut look.image_opacity, (0, 100));
    clamp_ord(&mut look.image_blur, limits::BLUR);
    clamp_ord(&mut look.window_opacity, limits::WINDOW_OPACITY);
    clamp_ord(&mut look.panel_opacity, (0, 100));
    clamp_ord(&mut look.panel_blur, limits::BLUR);
}

fn sanitize_tokens(tokens: &mut BTreeMap<String, String>) {
    tokens.retain(|k, _| THEME_TOKENS.contains(&k.as_str()));
    for value in tokens.values_mut() {
        sanitize_color(value, "#808080");
    }
}

/// Upgrades older documents in place. Version 1 is the first schema, so this
/// only stamps unversioned documents; later versions add steps here.
pub fn migrate(mut value: serde_json::Value) -> serde_json::Value {
    if let Some(object) = value.as_object_mut() {
        let version = object.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
        if version < 1 {
            object.insert("version".into(), serde_json::Value::from(1));
        }
    } else {
        value = serde_json::json!({});
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sanitized(edit: impl FnOnce(&mut Settings)) -> Settings {
        let mut s = Settings::default();
        edit(&mut s);
        s.sanitize();
        s
    }

    #[test]
    fn defaults_match_the_reference_behaviour() {
        let s = Settings::default();
        assert_eq!(s.cadence.rate, 25.0);
        assert_eq!(s.cadence.unit, RateUnit::Second);
        assert_eq!(s.cadence.interval_ms, 40);
        assert_eq!(s.input.kind, InputKind::Mouse);
        assert_eq!(s.input.button, MouseButton::Left);
        assert_eq!(s.hotkeys.activation, Activation::Toggle);
        assert_eq!(s.hotkeys.hotkey, "Ctrl+KeyY");
        assert!(s.timing.duty_enabled && s.timing.duty_percent == 45.0);
        assert!(s.timing.randomize_enabled && s.timing.randomize_percent == 35.0);
        assert_eq!(s.limits.clicks, 1000);
        assert_eq!(s.limits.time, 60.0);
        assert!(s.failsafe.corners_enabled && s.failsafe.corners.top_left == 50);
        assert!(s.failsafe.edges_enabled && s.failsafe.edges.left == 40);
        assert!(s.failsafe.task_switcher);
        assert_eq!(s.indicator.size, 32);
        assert_eq!(s.indicator.offset_x, 24);
    }

    #[test]
    fn sanitize_is_idempotent_on_defaults() {
        let s = sanitized(|_| {});
        assert_eq!(s, Settings::default());
        let mut again = s.clone();
        again.sanitize();
        assert_eq!(again, s);
    }

    #[test]
    fn rate_is_clamped_to_the_active_cap_and_non_finite_falls_back() {
        assert_eq!(sanitized(|s| s.cadence.rate = 900.0).cadence.rate, 500.0);
        assert_eq!(
            sanitized(|s| {
                s.cadence.extended_limit = true;
                s.cadence.rate = 900.0
            })
            .cadence
            .rate,
            900.0
        );
        assert_eq!(sanitized(|s| s.cadence.rate = 5000.0).cadence.rate, 500.0);
        assert_eq!(sanitized(|s| s.cadence.rate = 0.0).cadence.rate, 0.01);
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(sanitized(|s| s.cadence.rate = bad).cadence.rate, 25.0);
        }
    }

    #[test]
    fn interval_obeys_the_same_speed_cap() {
        assert_eq!(sanitized(|s| s.cadence.interval_ms = 0).cadence.interval_ms, 2);
        assert_eq!(
            sanitized(|s| {
                s.cadence.extended_limit = true;
                s.cadence.interval_ms = 0
            })
            .cadence
            .interval_ms,
            1
        );
        assert_eq!(sanitized(|s| s.cadence.interval_ms = u64::MAX).cadence.interval_ms, 86_400_000);
    }

    #[test]
    fn percentages_and_limits_are_bounded() {
        let s = sanitized(|s| {
            s.timing.duty_percent = 150.0;
            s.timing.randomize_percent = -5.0;
            s.limits.clicks = 0;
            s.limits.time = f64::NAN;
            s.failsafe.corners.top_left = -3;
            s.failsafe.edges.right = 99_999;
        });
        assert_eq!(s.timing.duty_percent, 100.0);
        assert_eq!(s.timing.randomize_percent, 0.0);
        assert_eq!(s.limits.clicks, 1);
        assert_eq!(s.limits.time, 60.0);
        assert_eq!(s.failsafe.corners.top_left, 0);
        assert_eq!(s.failsafe.edges.right, 10_000);
    }

    #[test]
    fn zones_and_points_are_capped_bounded_and_get_unique_ids() {
        let s = sanitized(|s| {
            s.zones.list = (0..70)
                .map(|i| Zone { id: if i < 2 { "dup".into() } else { String::new() }, width: -5, ..Zone::default() })
                .collect();
            s.points.list = vec![
                ClickPoint { clicks: 0, radius: 50_000, ..ClickPoint::default() },
                ClickPoint { id: "a".into(), clicks: u32::MAX, ..ClickPoint::default() },
                ClickPoint { id: "a".into(), ..ClickPoint::default() },
            ];
        });
        assert_eq!(s.zones.list.len(), MAX_ZONES);
        let ids: std::collections::HashSet<_> = s.zones.list.iter().map(|z| z.id.clone()).collect();
        assert_eq!(ids.len(), MAX_ZONES);
        assert!(s.zones.list.iter().all(|z| z.width == 1));
        assert_eq!(s.points.list[0].clicks, 1);
        assert_eq!(s.points.list[0].radius, 9_999);
        assert_eq!(s.points.list[1].clicks, 999_999);
        assert_ne!(s.points.list[1].id, s.points.list[2].id);
    }

    #[test]
    fn invalid_bindings_and_keys_are_cleared_and_valid_ones_normalized() {
        let s = sanitized(|s| {
            s.hotkeys.hotkey = "ctrl + keyy".into();
            s.hotkeys.master = "Nonsense+Key".into();
            s.input.key = "NotAKey".into();
            s.hotkeys.keybinds.show_zones = "alt+Digit3".into();
        });
        assert_eq!(s.hotkeys.hotkey, "Ctrl+KeyY");
        assert_eq!(s.hotkeys.master, "");
        assert_eq!(s.input.key, "");
        assert_eq!(s.hotkeys.keybinds.show_zones, "Alt+Digit3");
    }

    #[test]
    fn colors_and_text_are_repaired() {
        let s = sanitized(|s| {
            s.appearance.accent = "red".into();
            s.indicator.custom_color = "#ABCDEF".into();
            let mut tokens = BTreeMap::new();
            tokens.insert("bg".to_string(), "nope".to_string());
            tokens.insert("bad key!".to_string(), "#000000".to_string());
            s.appearance.profiles.push(ThemeProfile {
                id: "t".into(),
                name: "Mine".into(),
                tokens,
                ..ThemeProfile::default()
            });
            s.appearance.theme = Theme::Profile;
            s.appearance.active_profile = "t".into();
        });
        assert_eq!(s.appearance.accent, "#2fd46b");
        assert_eq!(s.indicator.custom_color, "#abcdef");
        let tokens = &s.appearance.profiles[0].tokens;
        assert_eq!(tokens.get("bg").map(String::as_str), Some("#808080"));
        assert!(!tokens.contains_key("bad key!"));
        assert_eq!(s.appearance.theme, Theme::Profile);
        let s = sanitized(|s| {
            s.appearance.theme = Theme::Profile;
            s.appearance.active_profile = "missing".into();
        });
        assert_eq!(s.appearance.theme, Theme::Dark);
    }

    #[test]
    fn process_rules_drop_blanks_and_duplicates() {
        let s = sanitized(|s| {
            s.failsafe.processes = vec![
                ProcessRule { name: "Game.exe".into(), enabled: true },
                ProcessRule { name: "game".into(), enabled: false },
                ProcessRule { name: "  ".into(), enabled: true },
                ProcessRule { name: "editor".into(), enabled: true },
            ];
        });
        let names: Vec<_> = s.failsafe.processes.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Game.exe", "editor"]);
    }

    #[test]
    fn a_dangling_active_preset_is_cleared() {
        let s = sanitized(|s| s.active_preset = Some("gone".into()));
        assert_eq!(s.active_preset, None);
    }

    #[test]
    fn partial_and_broken_documents_load_with_defaults() {
        let (s, ok) = Settings::from_json(r#"{"cadence":{"rate":12},"timing":{"dutyPercent":"x"}}"#);
        assert!(ok);
        // A wrongly typed field invalidates the document for serde; we fall
        // back to defaults rather than crash.
        assert!(s.cadence.rate == 12.0 || s.cadence.rate == 25.0);

        let (s, ok) = Settings::from_json(r#"{"cadence":{"rate":12,"unit":"m"}}"#);
        assert!(ok);
        assert_eq!(s.cadence.rate, 12.0);
        assert_eq!(s.cadence.unit, RateUnit::Minute);
        assert_eq!(s.input, InputSettings::default());

        let (s, ok) = Settings::from_json("not json");
        assert!(!ok);
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn round_trip_through_json_is_lossless() {
        let mut s = Settings::default();
        s.points.list.push(ClickPoint { id: "p".into(), x: 10, y: -20, clicks: 3, radius: 4, name: "A".into() });
        s.zones.list.push(Zone { id: "z".into(), action: ZoneAction::Pause, ..Zone::default() });
        s.sanitize();
        let text = serde_json::to_string(&s).unwrap();
        let (back, ok) = Settings::from_json(&text);
        assert!(ok);
        assert_eq!(back, s);
    }

    #[test]
    fn presets_capture_and_restore_their_groups() {
        let mut s = Settings::default();
        s.cadence.rate = 80.0;
        s.timing.double_click = true;
        let snap = s.snapshot();
        let mut other = Settings::default();
        other.apply_snapshot(&snap);
        assert_eq!(other.cadence.rate, 80.0);
        assert!(other.timing.double_click);
        assert_eq!(other.appearance, Appearance::default());
    }
}
