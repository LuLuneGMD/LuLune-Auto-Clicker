//! The operating-system boundary.
//!
//! The engine and the app only ever talk to these traits. `clicker-platform`
//! implements them once per OS (Windows, macOS, Linux X11, Linux Wayland), and
//! the tests implement them with fakes and a virtual clock.

use crate::hotkey::InputEvent;
use crate::keys::Key;
use crate::settings::MouseButton;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Screen rectangle in desktop coordinates: physical pixels on Windows and
/// Linux, points on macOS (the units each OS reports the cursor in).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(&self) -> i32 {
        self.x.saturating_add(self.width)
    }

    pub fn bottom(&self) -> i32 {
        self.y.saturating_add(self.height)
    }

    /// Half-open containment: the right and bottom edges are outside.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Rect::new(x, y, self.right().max(other.right()) - x, self.bottom().max(other.bottom()) - y)
    }

    /// Rectangle spanned by two corners given in any order.
    pub fn from_corners(a: Point, b: Point) -> Rect {
        let x = a.x.min(b.x);
        let y = a.y.min(b.y);
        Rect::new(x, y, (a.x - b.x).abs().max(1), (a.y - b.y).abs().max(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Mouse(MouseButton),
    Key { key: Key, shift: bool },
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct InjectError(pub String);

/// Synthesizes input. Implementations tag their events so the hotkey listener
/// can recognize (and ignore) them.
pub trait InputInjector: Send {
    /// Presses or releases the action's button or key.
    fn set(&mut self, action: Action, down: bool) -> Result<(), InjectError>;

    /// Presses and releases `count` times in a single OS call where possible,
    /// for zero-length clicks at very high rates.
    fn tap(&mut self, action: Action, count: u32) -> Result<(), InjectError> {
        for _ in 0..count {
            self.set(action, true)?;
            self.set(action, false)?;
        }
        Ok(())
    }

    fn move_to(&mut self, point: Point) -> Result<(), InjectError>;

    /// Releases anything this injector still holds (called on every stop).
    fn release_all(&mut self) {}
}

/// Sleeps until absolute deadlines with sub-millisecond precision.
pub trait PreciseTimer: Send {
    fn now(&self) -> Instant;
    fn sleep_until(&mut self, deadline: Instant);
}

pub trait CursorInfo: Send + Sync {
    /// Current pointer position, or `None` when the OS does not expose it
    /// (pure Wayland sessions).
    fn cursor(&self) -> Option<Point>;
}

pub trait ScreenInfo: Send + Sync {
    /// Monitor rectangles; empty when unknown.
    fn monitors(&self) -> Vec<Rect>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundApp {
    /// Executable file name, e.g. `game.exe`, `Safari`, `firefox`.
    pub name: String,
    pub pid: u32,
    /// Windows only: the app runs elevated while we do not, so injected input
    /// will be blocked by the OS (UIPI).
    pub elevated: bool,
}

pub trait ForegroundProcess: Send + Sync {
    fn foreground(&self) -> Option<ForegroundApp>;

    /// The OS task switcher (Alt+Tab view) is on screen.
    fn task_switcher_visible(&self) -> bool {
        false
    }
}

pub type InputSink = Box<dyn FnMut(ListenerEvent) + Send>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenerEvent {
    Input(InputEvent),
    /// Key-up events may have been lost (secure desktop, device reset).
    Resync,
}

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ListenerError(pub String);

/// Observes global key and button events without consuming them.
pub trait HotkeyListener: Send {
    fn start(&mut self, sink: InputSink) -> Result<(), ListenerError>;
    fn stop(&mut self);
    fn is_running(&self) -> bool;
    /// Says whether mouse buttons matter right now. Where observing the mouse
    /// has a cost for the whole system, the listener stops doing it.
    fn watch_mouse(&mut self, _needed: bool) {}
}

/// Virtual clock for tests: `sleep_until` jumps instead of waiting.
#[derive(Clone, Debug)]
pub struct VirtualTimer {
    base: Instant,
    offset: Duration,
}

impl VirtualTimer {
    pub fn new() -> Self {
        Self { base: Instant::now(), offset: Duration::ZERO }
    }

    pub fn elapsed(&self) -> Duration {
        self.offset
    }

    pub fn advance(&mut self, by: Duration) {
        self.offset += by;
    }
}

impl Default for VirtualTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl PreciseTimer for VirtualTimer {
    fn now(&self) -> Instant {
        self.base + self.offset
    }

    fn sleep_until(&mut self, deadline: Instant) {
        let target = deadline.saturating_duration_since(self.base);
        if target > self.offset {
            self.offset = target;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_geometry() {
        let r = Rect::new(0, 0, 100, 50);
        assert!(r.contains(Point::new(0, 0)));
        assert!(r.contains(Point::new(99, 49)));
        assert!(!r.contains(Point::new(100, 10)));
        assert!(!r.contains(Point::new(-1, 10)));
        let u = r.union(&Rect::new(-20, 10, 10, 100));
        assert_eq!(u, Rect::new(-20, 0, 120, 110));
        assert_eq!(Rect::from_corners(Point::new(10, 30), Point::new(5, 2)), Rect::new(5, 2, 5, 28));
    }

    #[test]
    fn virtual_timer_jumps_forward_only() {
        let mut t = VirtualTimer::new();
        let start = t.now();
        t.sleep_until(start + Duration::from_millis(5));
        assert_eq!(t.elapsed(), Duration::from_millis(5));
        t.sleep_until(start + Duration::from_millis(1));
        assert_eq!(t.elapsed(), Duration::from_millis(5));
    }
}
