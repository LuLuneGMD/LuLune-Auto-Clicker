//! Sizes the main window to the page it shows and keeps it on the screen.
//!
//! Each page has its own size, so the window grows and shrinks as the user
//! moves between pages. Near the bottom of the screen a tall page has to push
//! the window up; `Home` remembers where it was, to put it back afterwards.

use crate::state::{lock, Shared};
use crate::views;
use clicker_core::platform::{Point, Rect};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::{PhysicalPosition, PhysicalSize};

/// Where the window was before the app had to move it.
#[derive(Default)]
pub struct Home(Mutex<Option<Shift>>);

#[derive(Clone, Copy)]
struct Shift {
    from: Point,
    to: Point,
}

impl Home {
    /// The place the user chose, for a window found at `at`.
    pub fn of(&self, at: Point) -> Point {
        match *lock(&self.0) {
            Some(shift) if shift.to == at => shift.from,
            _ => at,
        }
    }

    fn set(&self, from: Point, to: Point) {
        *lock(&self.0) = (from != to).then_some(Shift { from, to });
    }
}

/// Fits a window of the given size in `area`, as close to `at` as possible.
fn place(area: Rect, at: Point, size: (i32, i32)) -> Rect {
    let width = size.0.min(area.width);
    let height = size.1.min(area.height);
    let x = at.x.min(area.right() - width).max(area.x);
    let y = at.y.min(area.bottom() - height).max(area.y);
    Rect::new(x, y, width, height)
}

fn centred(area: Rect, size: (i32, i32)) -> Point {
    Point { x: area.x + (area.width - size.0) / 2, y: area.y + (area.height - size.1) / 2 }
}

/// Gives the window the size its page needs, in logical pixels. Returns the
/// size it got, smaller when the screen is too small.
pub fn fit_main(core: &Shared, width: f64, height: f64) -> (f64, f64) {
    let Some(w) = views::main_window(core) else {
        return (width, height);
    };
    let scale = w.scale_factor().unwrap_or(1.0);
    let wanted = ((width * scale).round() as i32, (height * scale).round() as i32);
    let monitor = w.current_monitor().ok().flatten().or_else(|| w.primary_monitor().ok().flatten());
    let (Some(monitor), Ok(outer)) = (monitor, w.outer_position()) else {
        let _ = w.set_size(PhysicalSize::new(wanted.0 as u32, wanted.1 as u32));
        return (width, height);
    };
    let area = monitor.work_area();
    let area = Rect::new(area.position.x, area.position.y, area.size.width as i32, area.size.height as i32);
    // On Windows an invisible frame surrounds the part one can see.
    let inner = w.inner_position().unwrap_or(outer);
    let frame = Point { x: inner.x - outer.x, y: inner.y - outer.y };

    let at = Point { x: outer.x, y: outer.y };
    let settings = core.store.settings();
    let placed_before = settings.behavior.remember_window_position && settings.behavior.window_position.valid;
    let first = !core.ui_ready.load(Ordering::SeqCst) && !placed_before;
    let from = if first {
        let c = centred(area, wanted);
        Point { x: c.x - frame.x, y: c.y - frame.y }
    } else {
        core.home.of(at)
    };
    let visible = Point { x: from.x + frame.x, y: from.y + frame.y };
    let fitted = place(area, visible, wanted);
    let to = Point { x: fitted.x - frame.x, y: fitted.y - frame.y };
    // Set before moving: the move event reads it.
    if first {
        core.home.set(to, to);
    } else {
        core.home.set(from, to);
    }

    let size = PhysicalSize::new(fitted.width as u32, fitted.height as u32);
    let position = PhysicalPosition::new(to.x, to.y);
    // macOS may keep the bottom edge in place while resizing, so its position
    // always comes last. Elsewhere, go up before growing down.
    if to.y < at.y && !cfg!(target_os = "macos") {
        let _ = w.set_position(position);
        let _ = w.set_size(size);
    } else {
        let _ = w.set_size(size);
        if to != at || cfg!(target_os = "macos") {
            let _ = w.set_position(position);
        }
    }
    (f64::from(fitted.width) / scale, f64::from(fitted.height) / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0, 0, 1920, 1040);

    #[test]
    fn a_window_that_fits_stays_where_it_is() {
        assert_eq!(place(AREA, Point { x: 300, y: 200 }, (800, 600)), Rect::new(300, 200, 800, 600));
    }

    #[test]
    fn a_tall_page_pushes_the_window_up_just_enough() {
        assert_eq!(place(AREA, Point { x: 300, y: 800 }, (800, 600)), Rect::new(300, 440, 800, 600));
    }

    #[test]
    fn a_page_larger_than_the_screen_is_cut_to_it() {
        assert_eq!(place(AREA, Point { x: 50, y: 50 }, (2500, 1500)), AREA);
    }

    #[test]
    fn screens_left_of_the_main_one_have_negative_positions() {
        let left = Rect::new(-1920, 0, 1920, 1040);
        assert_eq!(place(left, Point { x: -500, y: 100 }, (1000, 500)), Rect::new(-1000, 100, 1000, 500));
    }

    #[test]
    fn the_window_goes_home_unless_the_user_moved_it() {
        let home = Home::default();
        let (low, high) = (Point { x: 300, y: 800 }, Point { x: 300, y: 440 });
        home.set(low, high);
        assert_eq!(home.of(high), low);
        let elsewhere = Point { x: 10, y: 20 };
        assert_eq!(home.of(elsewhere), elsewhere);
    }
}
