//! Failsafes: screen corners and edges, stop/pause/start zones, the task
//! switcher and the allowed/blocked app lists.
//!
//! [`Failsafes`] implements the engine's [`Guard`]. It reads the cursor and
//! the foreground app through the platform traits; the geometry is pure.

use crate::engine::{Guard, Verdict};
use crate::platform::{CursorInfo, ForegroundProcess, Point, Rect};
use crate::settings::{Corners, Edges, ProcessMode, Settings, ZoneAction};
use crate::stop::StopReason;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The foreground app is looked up at most this often (it costs a few system
/// calls; the cursor is read on every check).
pub const FOREGROUND_POLL: Duration = Duration::from_millis(100);

/// Lower-cased executable name without directory and without `.exe`/`.app`.
pub fn normalize_process_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    let lower = base.to_lowercase();
    for suffix in [".exe", ".app"] {
        if let Some(stem) = lower.strip_suffix(suffix) {
            return stem.to_string();
        }
    }
    lower
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

fn inside_any(monitors: &[Rect], p: Point) -> bool {
    monitors.iter().any(|m| m.contains(p))
}

/// Is `p` within a corner box of any monitor? Corners shared with a
/// neighbouring monitor do not count, so crossing between screens is safe.
pub fn corner_hit(p: Point, monitors: &[Rect], sizes: &Corners) -> bool {
    monitors.iter().any(|m| {
        if !m.contains(p) {
            return false;
        }
        let checks = [
            (sizes.top_left, p.x - m.x, p.y - m.y, Point::new(m.x - 1, m.y - 1)),
            (sizes.top_right, m.right() - 1 - p.x, p.y - m.y, Point::new(m.right(), m.y - 1)),
            (sizes.bottom_left, p.x - m.x, m.bottom() - 1 - p.y, Point::new(m.x - 1, m.bottom())),
            (sizes.bottom_right, m.right() - 1 - p.x, m.bottom() - 1 - p.y, Point::new(m.right(), m.bottom())),
        ];
        checks
            .iter()
            .any(|&(size, dx, dy, outside)| size > 0 && dx < size && dy < size && !inside_any(monitors, outside))
    })
}

/// Is `p` within an edge strip of the desktop? Only outer edges count: the
/// border between two side-by-side monitors is not an edge.
pub fn edge_hit(p: Point, monitors: &[Rect], widths: &Edges) -> Option<Side> {
    for m in monitors.iter().filter(|m| m.contains(p)) {
        let sides = [
            (Side::Top, widths.top, p.y - m.y, Point::new(p.x, m.y - 1)),
            (Side::Right, widths.right, m.right() - 1 - p.x, Point::new(m.right(), p.y)),
            (Side::Bottom, widths.bottom, m.bottom() - 1 - p.y, Point::new(p.x, m.bottom())),
            (Side::Left, widths.left, p.x - m.x, Point::new(m.x - 1, p.y)),
        ];
        for (side, width, distance, beyond) in sides {
            if width > 0 && distance < width && !inside_any(monitors, beyond) {
                return Some(side);
            }
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneRect {
    pub name: String,
    pub rect: Rect,
    pub action: ZoneAction,
}

/// What the zones say about a cursor position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ZoneVerdict {
    Clear,
    Pause,
    Stop(String),
}

pub fn zone_verdict(p: Point, zones: &[ZoneRect]) -> ZoneVerdict {
    let mut verdict = ZoneVerdict::Clear;
    for zone in zones.iter().filter(|z| z.rect.contains(p)) {
        match zone.action {
            ZoneAction::Stop => return ZoneVerdict::Stop(zone.name.clone()),
            ZoneAction::Pause => verdict = ZoneVerdict::Pause,
            ZoneAction::Start => {}
        }
    }
    verdict
}

/// Start zone under the cursor, if any.
pub fn start_zone_at(p: Point, zones: &[ZoneRect]) -> Option<&ZoneRect> {
    zones.iter().find(|z| z.action == ZoneAction::Start && z.rect.contains(p))
}

pub fn zone_display_name(name: &str, index: usize) -> String {
    if name.trim().is_empty() {
        format!("Zone {}", index + 1)
    } else {
        name.trim().to_string()
    }
}

/// Snapshot of the failsafe settings used for one run.
#[derive(Clone, Debug, Default)]
pub struct FailsafeConfig {
    pub corners: Option<Corners>,
    pub edges: Option<Edges>,
    pub zones: Vec<ZoneRect>,
    pub task_switcher: bool,
    pub process_filter: Option<(ProcessMode, Vec<String>)>,
    /// Set when a start zone launched the run: leaving it ends the run.
    pub start_zone: Option<ZoneRect>,
}

impl FailsafeConfig {
    pub fn from_settings(settings: &Settings) -> Self {
        let f = &settings.failsafe;
        let zones = if settings.zones.enabled {
            settings
                .zones
                .list
                .iter()
                .enumerate()
                .filter(|(_, z)| z.enabled)
                .map(|(i, z)| ZoneRect {
                    name: zone_display_name(&z.name, i),
                    rect: Rect::new(z.x, z.y, z.width, z.height),
                    action: z.action,
                })
                .collect()
        } else {
            Vec::new()
        };
        let process_filter = f.process_filter_enabled.then(|| {
            let names = f.processes.iter().filter(|r| r.enabled).map(|r| normalize_process_name(&r.name)).collect();
            (f.process_mode, names)
        });
        Self {
            corners: f.corners_enabled.then(|| f.corners.clone()),
            edges: f.edges_enabled.then(|| f.edges.clone()),
            zones,
            task_switcher: f.task_switcher,
            process_filter,
            start_zone: None,
        }
    }

    pub fn needs_cursor(&self) -> bool {
        self.corners.is_some() || self.edges.is_some() || !self.zones.is_empty() || self.start_zone.is_some()
    }
}

/// Checks one cursor position against corners, edges and zones.
pub fn cursor_verdict(config: &FailsafeConfig, monitors: &[Rect], p: Point) -> Verdict {
    if let Some(corners) = &config.corners {
        if corner_hit(p, monitors, corners) {
            return Verdict::Stop(StopReason::Corner);
        }
    }
    if let Some(edges) = &config.edges {
        if edge_hit(p, monitors, edges).is_some() {
            return Verdict::Stop(StopReason::Edge);
        }
    }
    if let Some(zone) = &config.start_zone {
        if !zone.rect.contains(p) {
            return Verdict::Stop(StopReason::LeftStartZone { name: zone.name.clone() });
        }
    }
    match zone_verdict(p, &config.zones) {
        ZoneVerdict::Stop(name) => Verdict::Stop(StopReason::Zone { name }),
        ZoneVerdict::Pause => Verdict::Pause,
        ZoneVerdict::Clear => Verdict::Run,
    }
}

pub fn process_verdict(mode: ProcessMode, names: &[String], foreground: &str) -> Verdict {
    let current = normalize_process_name(foreground);
    let listed = names.contains(&current);
    match (mode, listed) {
        (ProcessMode::Whitelist, false) => {
            Verdict::Stop(StopReason::ProcessNotAllowed { name: foreground.to_string() })
        }
        (ProcessMode::Blacklist, true) => Verdict::Stop(StopReason::ProcessBlocked { name: foreground.to_string() }),
        _ => Verdict::Run,
    }
}

/// The engine guard for real runs.
pub struct Failsafes<'a> {
    config: FailsafeConfig,
    monitors: Vec<Rect>,
    cursor: &'a dyn CursorInfo,
    foreground: &'a dyn ForegroundProcess,
    /// Raised by the hotkey listener on Alt+Tab / Cmd+Tab.
    task_switch_flag: Arc<AtomicBool>,
    next_foreground_check: Option<Instant>,
    last_foreground: Verdict,
}

impl<'a> Failsafes<'a> {
    pub fn new(
        config: FailsafeConfig,
        monitors: Vec<Rect>,
        cursor: &'a dyn CursorInfo,
        foreground: &'a dyn ForegroundProcess,
        task_switch_flag: Arc<AtomicBool>,
    ) -> Self {
        task_switch_flag.store(false, Ordering::Relaxed);
        Self {
            config,
            monitors,
            cursor,
            foreground,
            task_switch_flag,
            next_foreground_check: None,
            last_foreground: Verdict::Run,
        }
    }
}

impl Guard for Failsafes<'_> {
    fn check(&mut self, now: Instant) -> Verdict {
        if self.config.task_switcher && self.task_switch_flag.swap(false, Ordering::Relaxed) {
            return Verdict::Stop(StopReason::TaskSwitcher);
        }
        if self.config.needs_cursor() {
            if let Some(p) = self.cursor.cursor() {
                let verdict = cursor_verdict(&self.config, &self.monitors, p);
                if verdict != Verdict::Run {
                    return verdict;
                }
            }
        }
        let due = self.next_foreground_check.is_none_or(|t| now >= t);
        if due && (self.config.process_filter.is_some() || self.config.task_switcher) {
            self.next_foreground_check = Some(now + FOREGROUND_POLL);
            self.last_foreground = Verdict::Run;
            if self.config.task_switcher && self.foreground.task_switcher_visible() {
                self.last_foreground = Verdict::Stop(StopReason::TaskSwitcher);
            } else if let Some((mode, names)) = &self.config.process_filter {
                if let Some(app) = self.foreground.foreground() {
                    self.last_foreground = process_verdict(*mode, names, &app.name);
                }
            }
        }
        self.last_foreground.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::ForegroundApp;
    use std::sync::Mutex;

    fn corners(n: i32) -> Corners {
        Corners { top_left: n, top_right: n, bottom_left: n, bottom_right: n }
    }

    fn edges(n: i32) -> Edges {
        Edges { top: n, right: n, bottom: n, left: n }
    }

    const ONE: [Rect; 1] = [Rect::new(0, 0, 1920, 1080)];
    // Two monitors side by side, the right one taller and lower.
    const TWO: [Rect; 2] = [Rect::new(0, 0, 1920, 1080), Rect::new(1920, -200, 1080, 1920)];

    #[test]
    fn process_names_are_normalized() {
        assert_eq!(normalize_process_name("C:\\Games\\Game.EXE"), "game");
        assert_eq!(normalize_process_name("/Applications/Safari.app"), "safari");
        assert_eq!(normalize_process_name("firefox"), "firefox");
    }

    #[test]
    fn corners_trigger_inside_the_box_only() {
        let c = corners(50);
        assert!(corner_hit(Point::new(0, 0), &ONE, &c));
        assert!(corner_hit(Point::new(49, 49), &ONE, &c));
        assert!(!corner_hit(Point::new(50, 10), &ONE, &c));
        assert!(corner_hit(Point::new(1919, 1079), &ONE, &c));
        assert!(!corner_hit(Point::new(960, 540), &ONE, &c));
        let mut only_tr = corners(0);
        only_tr.top_right = 10;
        assert!(!corner_hit(Point::new(0, 0), &ONE, &only_tr));
        assert!(corner_hit(Point::new(1915, 3), &ONE, &only_tr));
    }

    #[test]
    fn shared_corners_and_edges_between_monitors_do_not_trigger() {
        let c = corners(50);
        let e = edges(40);
        // Top-right corner of the left monitor touches the right monitor.
        assert!(!corner_hit(Point::new(1915, 5), &TWO, &c));
        // The border between monitors is not an edge...
        assert_eq!(edge_hit(Point::new(1915, 500), &TWO, &e), None);
        assert_eq!(edge_hit(Point::new(1925, 500), &TWO, &e), None);
        // ...but the top of the left monitor still is.
        assert_eq!(edge_hit(Point::new(500, 5), &TWO, &e), Some(Side::Top));
        // And the right monitor's real outer edge.
        assert_eq!(edge_hit(Point::new(2995, 500), &TWO, &e), Some(Side::Right));
        assert_eq!(edge_hit(Point::new(2400, -195), &TWO, &e), Some(Side::Top));
    }

    #[test]
    fn zones_stop_pause_and_start() {
        let zones = vec![
            ZoneRect { name: "Pause".into(), rect: Rect::new(0, 0, 100, 100), action: ZoneAction::Pause },
            ZoneRect { name: "Stop".into(), rect: Rect::new(50, 50, 100, 100), action: ZoneAction::Stop },
            ZoneRect { name: "Go".into(), rect: Rect::new(500, 500, 10, 10), action: ZoneAction::Start },
        ];
        assert_eq!(zone_verdict(Point::new(10, 10), &zones), ZoneVerdict::Pause);
        assert_eq!(zone_verdict(Point::new(60, 60), &zones), ZoneVerdict::Stop("Stop".into()), "stop wins");
        assert_eq!(zone_verdict(Point::new(505, 505), &zones), ZoneVerdict::Clear);
        assert_eq!(start_zone_at(Point::new(505, 505), &zones).map(|z| z.name.as_str()), Some("Go"));
        assert_eq!(zone_display_name("  ", 2), "Zone 3");
    }

    #[test]
    fn process_lists() {
        let names = vec!["game".to_string()];
        assert_eq!(process_verdict(ProcessMode::Whitelist, &names, "Game.exe"), Verdict::Run);
        assert!(matches!(process_verdict(ProcessMode::Whitelist, &names, "chrome.exe"), Verdict::Stop(_)));
        assert!(matches!(process_verdict(ProcessMode::Blacklist, &names, "game.exe"), Verdict::Stop(_)));
        assert_eq!(process_verdict(ProcessMode::Blacklist, &names, "chrome.exe"), Verdict::Run);
    }

    struct FakeCursor(Mutex<Option<Point>>);
    impl CursorInfo for FakeCursor {
        fn cursor(&self) -> Option<Point> {
            *self.0.lock().unwrap()
        }
    }

    struct FakeForeground {
        name: Mutex<String>,
        switcher: AtomicBool,
        calls: Mutex<u32>,
    }
    impl ForegroundProcess for FakeForeground {
        fn foreground(&self) -> Option<ForegroundApp> {
            *self.calls.lock().unwrap() += 1;
            Some(ForegroundApp { name: self.name.lock().unwrap().clone(), pid: 1, elevated: false })
        }
        fn task_switcher_visible(&self) -> bool {
            self.switcher.load(Ordering::Relaxed)
        }
    }

    #[test]
    fn guard_combines_every_check_and_polls_the_foreground_sparingly() {
        let mut settings = Settings::default();
        settings.failsafe.process_filter_enabled = true;
        settings.failsafe.processes.push(crate::settings::ProcessRule { name: "game.exe".into(), enabled: true });
        let cursor = FakeCursor(Mutex::new(Some(Point::new(500, 500))));
        let fg = FakeForeground {
            name: Mutex::new("game.exe".into()),
            switcher: AtomicBool::new(false),
            calls: Mutex::new(0),
        };
        let flag = Arc::new(AtomicBool::new(true));
        let mut guard =
            Failsafes::new(FailsafeConfig::from_settings(&settings), ONE.to_vec(), &cursor, &fg, flag.clone());
        assert!(!flag.load(Ordering::Relaxed), "a stale Alt+Tab from before the run is cleared");

        let t0 = Instant::now();
        assert_eq!(guard.check(t0), Verdict::Run);
        assert_eq!(guard.check(t0 + Duration::from_millis(50)), Verdict::Run);
        assert_eq!(*fg.calls.lock().unwrap(), 1);

        *fg.name.lock().unwrap() = "chrome.exe".into();
        assert_eq!(guard.check(t0 + Duration::from_millis(60)), Verdict::Run, "cached");
        assert!(matches!(
            guard.check(t0 + Duration::from_millis(120)),
            Verdict::Stop(StopReason::ProcessNotAllowed { .. })
        ));

        *fg.name.lock().unwrap() = "game.exe".into();
        *cursor.0.lock().unwrap() = Some(Point::new(1, 1));
        assert_eq!(guard.check(t0 + Duration::from_millis(300)), Verdict::Stop(StopReason::Corner));

        *cursor.0.lock().unwrap() = Some(Point::new(500, 500));
        flag.store(true, Ordering::Relaxed);
        assert_eq!(guard.check(t0 + Duration::from_millis(310)), Verdict::Stop(StopReason::TaskSwitcher));
    }

    #[test]
    fn a_run_started_by_a_start_zone_ends_when_the_cursor_leaves_it() {
        let config = FailsafeConfig {
            start_zone: Some(ZoneRect {
                name: "Go".into(),
                rect: Rect::new(100, 100, 50, 50),
                action: ZoneAction::Start,
            }),
            ..FailsafeConfig::default()
        };
        assert_eq!(cursor_verdict(&config, &ONE, Point::new(120, 120)), Verdict::Run);
        assert_eq!(
            cursor_verdict(&config, &ONE, Point::new(10, 120)),
            Verdict::Stop(StopReason::LeftStartZone { name: "Go".into() })
        );
    }
}
