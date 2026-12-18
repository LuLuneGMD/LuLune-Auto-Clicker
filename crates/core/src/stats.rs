//! Usage statistics: totals, per-day history and recent sessions.
//! Stored as a small JSON document next to the settings.

use crate::dates;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_RECENT_SESSIONS: usize = 50;
pub const MAX_DAYS: usize = 400;
/// Sessions shorter than this (an accidental double press) are not recorded.
pub const MIN_SESSION_SECS: f64 = 0.2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Day {
    pub clicks: u64,
    pub seconds: f64,
    pub sessions: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    /// Unix seconds at start.
    pub started: i64,
    pub seconds: f64,
    pub clicks: u64,
    /// Requested cycles per second.
    pub requested_cps: f64,
    pub stop_reason: String,
}

impl Session {
    pub fn cps(&self) -> f64 {
        if self.seconds > 0.0 {
            self.clicks as f64 / self.seconds
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Stats {
    pub total_clicks: u64,
    pub total_seconds: f64,
    pub total_sessions: u64,
    pub longest: Option<Session>,
    pub fastest_cps: f64,
    pub first_used: Option<i64>,
    pub days: BTreeMap<String, Day>,
    pub recent: Vec<Session>,
}

impl Stats {
    pub fn record(&mut self, session: Session, utc_offset_secs: i32) -> bool {
        if session.seconds < MIN_SESSION_SECS || !session.seconds.is_finite() {
            return false;
        }
        self.total_clicks = self.total_clicks.saturating_add(session.clicks);
        self.total_seconds += session.seconds;
        self.total_sessions += 1;
        self.first_used = Some(self.first_used.map_or(session.started, |t| t.min(session.started)));
        // A rate measured over a handful of clicks is noise.
        if session.clicks >= 20 {
            self.fastest_cps = self.fastest_cps.max(session.cps());
        }
        if self.longest.as_ref().is_none_or_shorter(session.seconds) {
            self.longest = Some(session.clone());
        }
        let day = self.days.entry(dates::local_date(session.started, utc_offset_secs)).or_default();
        day.clicks = day.clicks.saturating_add(session.clicks);
        day.seconds += session.seconds;
        day.sessions += 1;
        while self.days.len() > MAX_DAYS {
            let oldest = self.days.keys().next().cloned();
            if let Some(key) = oldest {
                self.days.remove(&key);
            }
        }
        self.recent.insert(0, session);
        self.recent.truncate(MAX_RECENT_SESSIONS);
        true
    }

    /// The last `count` days ending at `today` (inclusive), oldest first,
    /// with empty days filled in.
    pub fn series(&self, today: &str, count: usize) -> Vec<(String, Day)> {
        let Some(end) = dates::parse_date(today) else { return Vec::new() };
        (0..count as i64)
            .rev()
            .map(|back| {
                let (y, m, d) = dates::civil_from_days(end - back);
                let key = format!("{y:04}-{m:02}-{d:02}");
                let day = self.days.get(&key).cloned().unwrap_or_default();
                (key, day)
            })
            .collect()
    }

    /// Consecutive days with at least one session, ending today or yesterday.
    pub fn streak(&self, today: &str) -> u32 {
        let Some(mut day) = dates::parse_date(today) else { return 0 };
        let has = |d: i64| {
            let (y, m, dd) = dates::civil_from_days(d);
            self.days.contains_key(&format!("{y:04}-{m:02}-{dd:02}"))
        };
        if !has(day) {
            day -= 1;
        }
        let mut streak = 0;
        while has(day) {
            streak += 1;
            day -= 1;
        }
        streak
    }
}

trait LongestExt {
    fn is_none_or_shorter(&self, seconds: f64) -> bool;
}

impl LongestExt for Option<&Session> {
    fn is_none_or_shorter(&self, seconds: f64) -> bool {
        self.is_none_or(|s| seconds > s.seconds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(started: i64, seconds: f64, clicks: u64) -> Session {
        Session { started, seconds, clicks, requested_cps: 25.0, stop_reason: "user".into() }
    }

    #[test]
    fn records_totals_days_and_records() {
        let mut stats = Stats::default();
        let day1 = 1_766_016_000; // 2025-12-18 00:00 UTC
        assert!(stats.record(session(day1 + 3600, 10.0, 250), 0));
        assert!(stats.record(session(day1 + 7200, 40.0, 400), 0));
        assert!(stats.record(session(day1 + 86_400, 5.0, 100), 0));
        assert!(!stats.record(session(day1, 0.05, 1), 0), "too short");
        assert_eq!(stats.total_clicks, 750);
        assert_eq!(stats.total_sessions, 3);
        assert_eq!(stats.total_seconds, 55.0);
        assert_eq!(stats.longest.as_ref().unwrap().seconds, 40.0);
        assert_eq!(stats.fastest_cps, 25.0);
        assert_eq!(stats.days["2025-12-18"], Day { clicks: 650, seconds: 50.0, sessions: 2 });
        assert_eq!(stats.recent[0].clicks, 100, "newest first");
        assert_eq!(stats.first_used, Some(day1 + 3600));
    }

    #[test]
    fn series_fills_gaps_and_streak_counts_consecutive_days() {
        let mut stats = Stats::default();
        let base = 1_766_016_000;
        for d in [0, 1, 3, 4] {
            stats.record(session(base + d * 86_400 + 60, 1.0, 10), 0);
        }
        let series = stats.series("2025-12-22", 5);
        let keys: Vec<_> = series.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["2025-12-18", "2025-12-19", "2025-12-20", "2025-12-21", "2025-12-22"]);
        assert_eq!(series[2].1, Day::default());
        assert_eq!(stats.streak("2025-12-22"), 2);
        assert_eq!(stats.streak("2025-12-23"), 2, "yesterday still counts");
        assert_eq!(stats.streak("2025-12-25"), 0);
    }

    #[test]
    fn history_is_bounded() {
        let mut stats = Stats::default();
        for i in 0..(MAX_DAYS as i64 + 30) {
            stats.record(session(i * 86_400, 1.0, 1), 0);
        }
        assert_eq!(stats.days.len(), MAX_DAYS);
        assert_eq!(stats.recent.len(), MAX_RECENT_SESSIONS);
    }
}
